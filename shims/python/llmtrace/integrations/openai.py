"""
OpenAI auto-instrumentation for LLMTrace.

Automatically traces all OpenAI API calls with debug support.
"""

import functools
import time
import uuid
from typing import Any, Dict, Optional

_original_chat_create = None
_original_completions_create = None
_original_embeddings_create = None
_patched = False


def patch_openai():
    """Patch OpenAI client to automatically trace all API calls."""
    global _original_chat_create, _original_completions_create, _original_embeddings_create, _patched

    if _patched:
        return

    try:
        import openai
    except ImportError:
        print("[LLMTrace] OpenAI not installed, skipping patch")
        return

    # Patch chat completions
    if hasattr(openai, 'OpenAI'):
        # v1.x API
        from openai.resources.chat import completions as chat_completions
        from openai.resources import completions, embeddings

        _original_chat_create = chat_completions.Completions.create
        chat_completions.Completions.create = _wrap_chat_create(_original_chat_create)

        _original_completions_create = completions.Completions.create
        completions.Completions.create = _wrap_completions_create(_original_completions_create)

        _original_embeddings_create = embeddings.Embeddings.create
        embeddings.Embeddings.create = _wrap_embeddings_create(_original_embeddings_create)
    else:
        # v0.x API
        _original_chat_create = openai.ChatCompletion.create
        openai.ChatCompletion.create = _wrap_chat_create(_original_chat_create)

        _original_completions_create = openai.Completion.create
        openai.Completion.create = _wrap_completions_create(_original_completions_create)

        _original_embeddings_create = openai.Embedding.create
        openai.Embedding.create = _wrap_embeddings_create(_original_embeddings_create)

    _patched = True
    print("[LLMTrace] OpenAI patched for auto-instrumentation")


def unpatch_openai():
    """Remove OpenAI patches."""
    global _original_chat_create, _original_completions_create, _original_embeddings_create, _patched

    if not _patched:
        return

    try:
        import openai

        if hasattr(openai, 'OpenAI'):
            from openai.resources.chat import completions as chat_completions
            from openai.resources import completions, embeddings

            if _original_chat_create:
                chat_completions.Completions.create = _original_chat_create
            if _original_completions_create:
                completions.Completions.create = _original_completions_create
            if _original_embeddings_create:
                embeddings.Embeddings.create = _original_embeddings_create
        else:
            if _original_chat_create:
                openai.ChatCompletion.create = _original_chat_create
            if _original_completions_create:
                openai.Completion.create = _original_completions_create
            if _original_embeddings_create:
                openai.Embedding.create = _original_embeddings_create

        _patched = False
    except ImportError:
        pass


def _wrap_chat_create(original):
    """Wrap chat.completions.create with tracing."""
    @functools.wraps(original)
    def wrapper(self, *args, **kwargs):
        import llmtrace

        obs_id = str(uuid.uuid4())
        trace_id = llmtrace._current_trace_id or str(uuid.uuid4())
        parent_id = llmtrace._observation_stack[-1] if llmtrace._observation_stack else None
        depth = len(llmtrace._observation_stack)

        model = kwargs.get('model', 'unknown')
        messages = kwargs.get('messages', [])

        # Build input data
        input_data = {
            "model": model,
            "messages": messages,
            "temperature": kwargs.get('temperature'),
            "max_tokens": kwargs.get('max_tokens'),
            "stream": kwargs.get('stream', False),
        }

        llmtrace._observation_stack.append(obs_id)
        start_time = time.time()

        # Check breakpoint before
        context = llmtrace.PausedContext(
            function_name="chat.completions.create",
            observation_type="generation",
            input=input_data,
            parent_id=parent_id,
            depth=depth
        )

        llmtrace._check_breakpoint(
            "chat.completions.create",
            "generation",
            "before",
            obs_id,
            trace_id,
            context
        )

        # Send observation start
        obs_data = {
            "type": "observation",
            "data": {
                "id": obs_id,
                "trace_id": trace_id,
                "parent_observation_id": parent_id,
                "name": "chat.completions.create",
                "observation_type": "generation",
                "start_time": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                "model": model,
                "input": input_data,
                "level": "DEFAULT"
            }
        }
        llmtrace._send_to_collector(obs_data)

        try:
            result = original(self, *args, **kwargs)

            duration = (time.time() - start_time) * 1000

            # Extract output data
            if hasattr(result, 'choices') and result.choices:
                output_content = result.choices[0].message.content if hasattr(result.choices[0], 'message') else str(result.choices[0])
                usage = result.usage if hasattr(result, 'usage') else None
            else:
                output_content = str(result)
                usage = None

            output_data = {
                "content": output_content,
                "finish_reason": result.choices[0].finish_reason if hasattr(result, 'choices') and result.choices else None,
            }

            # Update context with output
            context.output = output_data

            # Check breakpoint after
            llmtrace._check_breakpoint(
                "chat.completions.create",
                "generation",
                "after",
                obs_id,
                trace_id,
                context
            )

            # Send observation end
            update_data = {
                "type": "observation_update",
                "id": obs_id,
                "trace_id": trace_id,
                "output": output_data,
                "end_time": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                "duration": duration,
                "input_usage": usage.prompt_tokens if usage else None,
                "output_usage": usage.completion_tokens if usage else None,
                "total_usage": usage.total_tokens if usage else None,
            }
            llmtrace._send_to_collector(update_data)

            return result

        except Exception as e:
            duration = (time.time() - start_time) * 1000
            update_data = {
                "type": "observation_update",
                "id": obs_id,
                "trace_id": trace_id,
                "output": None,
                "end_time": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                "duration": duration,
                "level": "ERROR",
                "status_message": str(e)
            }
            llmtrace._send_to_collector(update_data)
            raise
        finally:
            llmtrace._observation_stack.pop()

    return wrapper


def _wrap_completions_create(original):
    """Wrap completions.create with tracing."""
    @functools.wraps(original)
    def wrapper(self, *args, **kwargs):
        import llmtrace

        obs_id = str(uuid.uuid4())
        trace_id = llmtrace._current_trace_id or str(uuid.uuid4())
        parent_id = llmtrace._observation_stack[-1] if llmtrace._observation_stack else None

        model = kwargs.get('model', 'unknown')
        prompt = kwargs.get('prompt', '')

        input_data = {
            "model": model,
            "prompt": prompt,
            "temperature": kwargs.get('temperature'),
            "max_tokens": kwargs.get('max_tokens'),
        }

        llmtrace._observation_stack.append(obs_id)
        start_time = time.time()

        # Send observation start
        obs_data = {
            "type": "observation",
            "data": {
                "id": obs_id,
                "trace_id": trace_id,
                "parent_observation_id": parent_id,
                "name": "completions.create",
                "observation_type": "generation",
                "start_time": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                "model": model,
                "input": input_data,
                "level": "DEFAULT"
            }
        }
        llmtrace._send_to_collector(obs_data)

        try:
            result = original(self, *args, **kwargs)

            duration = (time.time() - start_time) * 1000
            output_data = {
                "text": result.choices[0].text if hasattr(result, 'choices') and result.choices else str(result)
            }

            update_data = {
                "type": "observation_update",
                "id": obs_id,
                "trace_id": trace_id,
                "output": output_data,
                "end_time": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                "duration": duration,
            }
            llmtrace._send_to_collector(update_data)

            return result

        except Exception as e:
            duration = (time.time() - start_time) * 1000
            update_data = {
                "type": "observation_update",
                "id": obs_id,
                "trace_id": trace_id,
                "level": "ERROR",
                "status_message": str(e),
                "duration": duration,
            }
            llmtrace._send_to_collector(update_data)
            raise
        finally:
            llmtrace._observation_stack.pop()

    return wrapper


def _wrap_embeddings_create(original):
    """Wrap embeddings.create with tracing."""
    @functools.wraps(original)
    def wrapper(self, *args, **kwargs):
        import llmtrace

        obs_id = str(uuid.uuid4())
        trace_id = llmtrace._current_trace_id or str(uuid.uuid4())
        parent_id = llmtrace._observation_stack[-1] if llmtrace._observation_stack else None

        model = kwargs.get('model', 'unknown')
        input_text = kwargs.get('input', '')

        input_data = {
            "model": model,
            "input": input_text[:500] if isinstance(input_text, str) else str(input_text)[:500],
        }

        llmtrace._observation_stack.append(obs_id)
        start_time = time.time()

        obs_data = {
            "type": "observation",
            "data": {
                "id": obs_id,
                "trace_id": trace_id,
                "parent_observation_id": parent_id,
                "name": "embeddings.create",
                "observation_type": "generation",
                "start_time": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                "model": model,
                "input": input_data,
                "level": "DEFAULT"
            }
        }
        llmtrace._send_to_collector(obs_data)

        try:
            result = original(self, *args, **kwargs)

            duration = (time.time() - start_time) * 1000
            output_data = {
                "embedding_count": len(result.data) if hasattr(result, 'data') else 1,
                "dimensions": len(result.data[0].embedding) if hasattr(result, 'data') and result.data else 0
            }

            update_data = {
                "type": "observation_update",
                "id": obs_id,
                "trace_id": trace_id,
                "output": output_data,
                "end_time": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                "duration": duration,
            }
            llmtrace._send_to_collector(update_data)

            return result

        except Exception as e:
            duration = (time.time() - start_time) * 1000
            update_data = {
                "type": "observation_update",
                "id": obs_id,
                "trace_id": trace_id,
                "level": "ERROR",
                "status_message": str(e),
                "duration": duration,
            }
            llmtrace._send_to_collector(update_data)
            raise
        finally:
            llmtrace._observation_stack.pop()

    return wrapper

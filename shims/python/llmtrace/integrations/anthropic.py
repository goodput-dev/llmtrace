"""
Anthropic auto-instrumentation for LLMTrace.

Automatically traces all Anthropic API calls with debug support.
"""

import functools
import time
import uuid
from typing import Any, Dict

_original_messages_create = None
_patched = False


def patch_anthropic():
    """Patch Anthropic client to automatically trace all API calls."""
    global _original_messages_create, _patched

    if _patched:
        return

    try:
        from anthropic.resources import messages
        _original_messages_create = messages.Messages.create
        messages.Messages.create = _wrap_messages_create(_original_messages_create)
        _patched = True
        print("[LLMTrace] Anthropic patched for auto-instrumentation")
    except ImportError:
        print("[LLMTrace] Anthropic not installed, skipping patch")


def unpatch_anthropic():
    """Remove Anthropic patches."""
    global _original_messages_create, _patched

    if not _patched:
        return

    try:
        from anthropic.resources import messages
        if _original_messages_create:
            messages.Messages.create = _original_messages_create
        _patched = False
    except ImportError:
        pass


def _wrap_messages_create(original):
    """Wrap messages.create with tracing."""
    @functools.wraps(original)
    def wrapper(self, *args, **kwargs):
        import llmtrace

        obs_id = str(uuid.uuid4())
        trace_id = llmtrace._current_trace_id or str(uuid.uuid4())
        parent_id = llmtrace._observation_stack[-1] if llmtrace._observation_stack else None
        depth = len(llmtrace._observation_stack)

        model = kwargs.get('model', 'unknown')
        messages = kwargs.get('messages', [])
        system = kwargs.get('system', '')

        input_data = {
            "model": model,
            "system": system,
            "messages": messages,
            "max_tokens": kwargs.get('max_tokens'),
            "temperature": kwargs.get('temperature'),
        }

        llmtrace._observation_stack.append(obs_id)
        start_time = time.time()

        # Check breakpoint before
        context = llmtrace.PausedContext(
            function_name="messages.create",
            observation_type="generation",
            input=input_data,
            parent_id=parent_id,
            depth=depth
        )

        llmtrace._check_breakpoint(
            "messages.create",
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
                "name": "messages.create",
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

            # Extract output
            content = ""
            if hasattr(result, 'content') and result.content:
                content = result.content[0].text if hasattr(result.content[0], 'text') else str(result.content[0])

            output_data = {
                "content": content,
                "stop_reason": result.stop_reason if hasattr(result, 'stop_reason') else None,
            }

            # Extract usage
            usage = result.usage if hasattr(result, 'usage') else None

            # Update context
            context.output = output_data

            # Check breakpoint after
            llmtrace._check_breakpoint(
                "messages.create",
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
                "input_usage": usage.input_tokens if usage else None,
                "output_usage": usage.output_tokens if usage else None,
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

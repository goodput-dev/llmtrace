"""
LangChain auto-instrumentation for LLMTrace.

Provides a callback handler that traces all LangChain operations.
"""

import time
import uuid
from typing import Any, Dict, List, Optional

_patched = False


def patch_langchain():
    """Enable LangChain tracing via callback handler."""
    global _patched
    _patched = True
    print("[LLMTrace] LangChain callback handler available - use LLMTraceCallbackHandler")


def unpatch_langchain():
    """Disable LangChain tracing."""
    global _patched
    _patched = False


class LLMTraceCallbackHandler:
    """LangChain callback handler for LLMTrace integration."""

    def __init__(self):
        self.run_map: Dict[str, Dict] = {}

    def on_llm_start(
        self,
        serialized: Dict[str, Any],
        prompts: List[str],
        *,
        run_id: uuid.UUID,
        parent_run_id: Optional[uuid.UUID] = None,
        **kwargs: Any,
    ) -> None:
        """Called when LLM starts running."""
        import llmtrace

        obs_id = str(run_id)
        trace_id = llmtrace._current_trace_id or str(uuid.uuid4())
        parent_id = str(parent_run_id) if parent_run_id else (
            llmtrace._observation_stack[-1] if llmtrace._observation_stack else None
        )

        model = serialized.get('name', 'unknown')
        input_data = {
            "prompts": prompts,
            "model": model,
        }

        self.run_map[obs_id] = {
            "trace_id": trace_id,
            "parent_id": parent_id,
            "start_time": time.time(),
            "model": model,
        }

        llmtrace._observation_stack.append(obs_id)

        # Check breakpoint before
        context = llmtrace.PausedContext(
            function_name=f"llm:{model}",
            observation_type="generation",
            input=input_data,
            parent_id=parent_id,
            depth=len(llmtrace._observation_stack)
        )

        llmtrace._check_breakpoint(
            f"llm:{model}",
            "generation",
            "before",
            obs_id,
            trace_id,
            context
        )

        obs_data = {
            "type": "observation",
            "data": {
                "id": obs_id,
                "trace_id": trace_id,
                "parent_observation_id": parent_id,
                "name": f"llm:{model}",
                "observation_type": "generation",
                "start_time": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                "model": model,
                "input": input_data,
                "level": "DEFAULT"
            }
        }
        llmtrace._send_to_collector(obs_data)

    def on_llm_end(
        self,
        response: Any,
        *,
        run_id: uuid.UUID,
        **kwargs: Any,
    ) -> None:
        """Called when LLM ends running."""
        import llmtrace

        obs_id = str(run_id)
        run_data = self.run_map.get(obs_id, {})

        duration = (time.time() - run_data.get("start_time", time.time())) * 1000

        # Extract output
        output_text = ""
        if hasattr(response, 'generations') and response.generations:
            if response.generations[0]:
                output_text = response.generations[0][0].text

        output_data = {"text": output_text}

        # Check breakpoint after
        context = llmtrace.PausedContext(
            function_name=f"llm:{run_data.get('model', 'unknown')}",
            observation_type="generation",
            input={},
            output=output_data,
            parent_id=run_data.get("parent_id"),
            depth=len(llmtrace._observation_stack)
        )

        llmtrace._check_breakpoint(
            f"llm:{run_data.get('model', 'unknown')}",
            "generation",
            "after",
            obs_id,
            run_data.get("trace_id", ""),
            context
        )

        update_data = {
            "type": "observation_update",
            "id": obs_id,
            "trace_id": run_data.get("trace_id", ""),
            "output": output_data,
            "end_time": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            "duration": duration,
        }
        llmtrace._send_to_collector(update_data)

        if obs_id in self.run_map:
            del self.run_map[obs_id]

        if llmtrace._observation_stack and llmtrace._observation_stack[-1] == obs_id:
            llmtrace._observation_stack.pop()

    def on_llm_error(
        self,
        error: Exception,
        *,
        run_id: uuid.UUID,
        **kwargs: Any,
    ) -> None:
        """Called when LLM errors."""
        import llmtrace

        obs_id = str(run_id)
        run_data = self.run_map.get(obs_id, {})

        duration = (time.time() - run_data.get("start_time", time.time())) * 1000

        update_data = {
            "type": "observation_update",
            "id": obs_id,
            "trace_id": run_data.get("trace_id", ""),
            "level": "ERROR",
            "status_message": str(error),
            "duration": duration,
        }
        llmtrace._send_to_collector(update_data)

        if obs_id in self.run_map:
            del self.run_map[obs_id]

        if llmtrace._observation_stack and llmtrace._observation_stack[-1] == obs_id:
            llmtrace._observation_stack.pop()

    def on_chain_start(
        self,
        serialized: Dict[str, Any],
        inputs: Dict[str, Any],
        *,
        run_id: uuid.UUID,
        parent_run_id: Optional[uuid.UUID] = None,
        **kwargs: Any,
    ) -> None:
        """Called when chain starts running."""
        import llmtrace

        obs_id = str(run_id)
        trace_id = llmtrace._current_trace_id or str(uuid.uuid4())
        parent_id = str(parent_run_id) if parent_run_id else (
            llmtrace._observation_stack[-1] if llmtrace._observation_stack else None
        )

        chain_name = serialized.get('name', 'chain')

        self.run_map[obs_id] = {
            "trace_id": trace_id,
            "parent_id": parent_id,
            "start_time": time.time(),
            "name": chain_name,
        }

        llmtrace._observation_stack.append(obs_id)

        obs_data = {
            "type": "observation",
            "data": {
                "id": obs_id,
                "trace_id": trace_id,
                "parent_observation_id": parent_id,
                "name": chain_name,
                "observation_type": "span",
                "start_time": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                "input": inputs,
                "level": "DEFAULT"
            }
        }
        llmtrace._send_to_collector(obs_data)

    def on_chain_end(
        self,
        outputs: Dict[str, Any],
        *,
        run_id: uuid.UUID,
        **kwargs: Any,
    ) -> None:
        """Called when chain ends running."""
        import llmtrace

        obs_id = str(run_id)
        run_data = self.run_map.get(obs_id, {})

        duration = (time.time() - run_data.get("start_time", time.time())) * 1000

        update_data = {
            "type": "observation_update",
            "id": obs_id,
            "trace_id": run_data.get("trace_id", ""),
            "output": outputs,
            "end_time": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            "duration": duration,
        }
        llmtrace._send_to_collector(update_data)

        if obs_id in self.run_map:
            del self.run_map[obs_id]

        if llmtrace._observation_stack and llmtrace._observation_stack[-1] == obs_id:
            llmtrace._observation_stack.pop()

    def on_chain_error(
        self,
        error: Exception,
        *,
        run_id: uuid.UUID,
        **kwargs: Any,
    ) -> None:
        """Called when chain errors."""
        import llmtrace

        obs_id = str(run_id)
        run_data = self.run_map.get(obs_id, {})

        duration = (time.time() - run_data.get("start_time", time.time())) * 1000

        update_data = {
            "type": "observation_update",
            "id": obs_id,
            "trace_id": run_data.get("trace_id", ""),
            "level": "ERROR",
            "status_message": str(error),
            "duration": duration,
        }
        llmtrace._send_to_collector(update_data)

        if obs_id in self.run_map:
            del self.run_map[obs_id]

        if llmtrace._observation_stack and llmtrace._observation_stack[-1] == obs_id:
            llmtrace._observation_stack.pop()

    def on_tool_start(
        self,
        serialized: Dict[str, Any],
        input_str: str,
        *,
        run_id: uuid.UUID,
        parent_run_id: Optional[uuid.UUID] = None,
        **kwargs: Any,
    ) -> None:
        """Called when tool starts running."""
        import llmtrace

        obs_id = str(run_id)
        trace_id = llmtrace._current_trace_id or str(uuid.uuid4())
        parent_id = str(parent_run_id) if parent_run_id else (
            llmtrace._observation_stack[-1] if llmtrace._observation_stack else None
        )

        tool_name = serialized.get('name', 'tool')

        self.run_map[obs_id] = {
            "trace_id": trace_id,
            "parent_id": parent_id,
            "start_time": time.time(),
            "name": tool_name,
        }

        llmtrace._observation_stack.append(obs_id)

        obs_data = {
            "type": "observation",
            "data": {
                "id": obs_id,
                "trace_id": trace_id,
                "parent_observation_id": parent_id,
                "name": f"tool:{tool_name}",
                "observation_type": "span",
                "start_time": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                "input": {"input": input_str},
                "level": "DEFAULT"
            }
        }
        llmtrace._send_to_collector(obs_data)

    def on_tool_end(
        self,
        output: str,
        *,
        run_id: uuid.UUID,
        **kwargs: Any,
    ) -> None:
        """Called when tool ends running."""
        import llmtrace

        obs_id = str(run_id)
        run_data = self.run_map.get(obs_id, {})

        duration = (time.time() - run_data.get("start_time", time.time())) * 1000

        update_data = {
            "type": "observation_update",
            "id": obs_id,
            "trace_id": run_data.get("trace_id", ""),
            "output": {"output": output},
            "end_time": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            "duration": duration,
        }
        llmtrace._send_to_collector(update_data)

        if obs_id in self.run_map:
            del self.run_map[obs_id]

        if llmtrace._observation_stack and llmtrace._observation_stack[-1] == obs_id:
            llmtrace._observation_stack.pop()

    def on_tool_error(
        self,
        error: Exception,
        *,
        run_id: uuid.UUID,
        **kwargs: Any,
    ) -> None:
        """Called when tool errors."""
        import llmtrace

        obs_id = str(run_id)
        run_data = self.run_map.get(obs_id, {})

        duration = (time.time() - run_data.get("start_time", time.time())) * 1000

        update_data = {
            "type": "observation_update",
            "id": obs_id,
            "trace_id": run_data.get("trace_id", ""),
            "level": "ERROR",
            "status_message": str(error),
            "duration": duration,
        }
        llmtrace._send_to_collector(update_data)

        if obs_id in self.run_map:
            del self.run_map[obs_id]

        if llmtrace._observation_stack and llmtrace._observation_stack[-1] == obs_id:
            llmtrace._observation_stack.pop()

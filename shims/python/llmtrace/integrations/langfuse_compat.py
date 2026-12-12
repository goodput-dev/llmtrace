"""
Langfuse API compatibility layer.

Drop-in replacement for Langfuse SDK that routes to LLMTrace.
"""

import time
import uuid
from typing import Any, Dict, List, Optional


class LangfuseCompat:
    """
    Drop-in replacement for Langfuse client.

    Usage:
        # Instead of:
        # from langfuse import Langfuse
        # langfuse = Langfuse()

        # Use:
        from llmtrace.integrations import LangfuseCompat
        langfuse = LangfuseCompat()

        # Same API as Langfuse
        trace = langfuse.trace(name="my-trace")
        generation = trace.generation(...)
    """

    def __init__(
        self,
        public_key: Optional[str] = None,
        secret_key: Optional[str] = None,
        host: Optional[str] = None,
        **kwargs
    ):
        """Initialize Langfuse-compatible client."""
        import llmtrace

        # Keys are ignored - we use LLMTrace's configuration
        self._trace_map: Dict[str, 'TraceCompat'] = {}

    def trace(
        self,
        id: Optional[str] = None,
        name: Optional[str] = None,
        user_id: Optional[str] = None,
        session_id: Optional[str] = None,
        metadata: Optional[Dict] = None,
        tags: Optional[List[str]] = None,
        **kwargs
    ) -> 'TraceCompat':
        """Create a new trace."""
        trace_id = id or str(uuid.uuid4())
        trace = TraceCompat(
            trace_id=trace_id,
            name=name or "trace",
            user_id=user_id,
            session_id=session_id,
            metadata=metadata,
            tags=tags,
        )
        self._trace_map[trace_id] = trace
        return trace

    def flush(self):
        """Flush pending data (no-op for LLMTrace)."""
        pass

    def shutdown(self):
        """Shutdown client (no-op for LLMTrace)."""
        pass


class TraceCompat:
    """Langfuse Trace compatibility."""

    def __init__(
        self,
        trace_id: str,
        name: str,
        user_id: Optional[str] = None,
        session_id: Optional[str] = None,
        metadata: Optional[Dict] = None,
        tags: Optional[List[str]] = None,
    ):
        import llmtrace

        self.trace_id = trace_id
        self.name = name
        self._observations: Dict[str, 'ObservationCompat'] = {}

        # Set as current trace
        llmtrace._current_trace_id = trace_id

        # Send trace to collector
        trace_data = {
            "type": "trace",
            "data": {
                "id": trace_id,
                "name": name,
                "user_id": user_id,
                "session_id": session_id,
                "tags": tags or [],
                "metadata": metadata or {},
                "created_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                "public": False
            }
        }
        llmtrace._send_to_collector(trace_data)

    def generation(
        self,
        id: Optional[str] = None,
        name: Optional[str] = None,
        model: Optional[str] = None,
        input: Optional[Any] = None,
        output: Optional[Any] = None,
        metadata: Optional[Dict] = None,
        **kwargs
    ) -> 'GenerationCompat':
        """Create a generation observation."""
        obs_id = id or str(uuid.uuid4())
        gen = GenerationCompat(
            obs_id=obs_id,
            trace_id=self.trace_id,
            name=name or "generation",
            model=model,
            input=input,
            output=output,
            metadata=metadata,
        )
        self._observations[obs_id] = gen
        return gen

    def span(
        self,
        id: Optional[str] = None,
        name: Optional[str] = None,
        input: Optional[Any] = None,
        output: Optional[Any] = None,
        metadata: Optional[Dict] = None,
        **kwargs
    ) -> 'SpanCompat':
        """Create a span observation."""
        obs_id = id or str(uuid.uuid4())
        span = SpanCompat(
            obs_id=obs_id,
            trace_id=self.trace_id,
            name=name or "span",
            input=input,
            output=output,
            metadata=metadata,
        )
        self._observations[obs_id] = span
        return span

    def event(
        self,
        id: Optional[str] = None,
        name: Optional[str] = None,
        input: Optional[Any] = None,
        output: Optional[Any] = None,
        metadata: Optional[Dict] = None,
        **kwargs
    ) -> 'EventCompat':
        """Create an event observation."""
        obs_id = id or str(uuid.uuid4())
        event = EventCompat(
            obs_id=obs_id,
            trace_id=self.trace_id,
            name=name or "event",
            input=input,
            output=output,
            metadata=metadata,
        )
        self._observations[obs_id] = event
        return event


class ObservationCompat:
    """Base observation compatibility class."""

    def __init__(
        self,
        obs_id: str,
        trace_id: str,
        name: str,
        observation_type: str,
        input: Optional[Any] = None,
        output: Optional[Any] = None,
        metadata: Optional[Dict] = None,
        model: Optional[str] = None,
    ):
        import llmtrace

        self.obs_id = obs_id
        self.trace_id = trace_id
        self.name = name
        self.observation_type = observation_type
        self.start_time = time.time()

        parent_id = llmtrace._observation_stack[-1] if llmtrace._observation_stack else None
        llmtrace._observation_stack.append(obs_id)

        # Send observation start
        obs_data = {
            "type": "observation",
            "data": {
                "id": obs_id,
                "trace_id": trace_id,
                "parent_observation_id": parent_id,
                "name": name,
                "observation_type": observation_type,
                "start_time": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                "model": model,
                "input": input,
                "output": output,
                "level": "DEFAULT",
                "metadata": metadata or {}
            }
        }
        llmtrace._send_to_collector(obs_data)

        if output:
            self.end(output=output)

    def update(
        self,
        input: Optional[Any] = None,
        output: Optional[Any] = None,
        metadata: Optional[Dict] = None,
        **kwargs
    ):
        """Update observation."""
        import llmtrace

        update_data = {
            "type": "observation_update",
            "id": self.obs_id,
            "trace_id": self.trace_id,
        }
        if input is not None:
            update_data["input"] = input
        if output is not None:
            update_data["output"] = output
        if metadata is not None:
            update_data["metadata"] = metadata

        llmtrace._send_to_collector(update_data)
        return self

    def end(
        self,
        output: Optional[Any] = None,
        metadata: Optional[Dict] = None,
        **kwargs
    ):
        """End observation."""
        import llmtrace

        duration = (time.time() - self.start_time) * 1000

        update_data = {
            "type": "observation_update",
            "id": self.obs_id,
            "trace_id": self.trace_id,
            "output": output,
            "end_time": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            "duration": duration,
        }
        if metadata:
            update_data["metadata"] = metadata

        llmtrace._send_to_collector(update_data)

        if llmtrace._observation_stack and llmtrace._observation_stack[-1] == self.obs_id:
            llmtrace._observation_stack.pop()

        return self


class GenerationCompat(ObservationCompat):
    """Generation observation compatibility."""

    def __init__(
        self,
        obs_id: str,
        trace_id: str,
        name: str,
        model: Optional[str] = None,
        input: Optional[Any] = None,
        output: Optional[Any] = None,
        metadata: Optional[Dict] = None,
    ):
        super().__init__(
            obs_id=obs_id,
            trace_id=trace_id,
            name=name,
            observation_type="generation",
            input=input,
            output=output,
            metadata=metadata,
            model=model,
        )


class SpanCompat(ObservationCompat):
    """Span observation compatibility."""

    def __init__(
        self,
        obs_id: str,
        trace_id: str,
        name: str,
        input: Optional[Any] = None,
        output: Optional[Any] = None,
        metadata: Optional[Dict] = None,
    ):
        super().__init__(
            obs_id=obs_id,
            trace_id=trace_id,
            name=name,
            observation_type="span",
            input=input,
            output=output,
            metadata=metadata,
        )


class EventCompat(ObservationCompat):
    """Event observation compatibility."""

    def __init__(
        self,
        obs_id: str,
        trace_id: str,
        name: str,
        input: Optional[Any] = None,
        output: Optional[Any] = None,
        metadata: Optional[Dict] = None,
    ):
        super().__init__(
            obs_id=obs_id,
            trace_id=trace_id,
            name=name,
            observation_type="event",
            input=input,
            output=output,
            metadata=metadata,
        )

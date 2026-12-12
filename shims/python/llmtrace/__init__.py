"""
LLMTrace Python Shim with Debug Support

This module provides Python decorators and context managers for tracing
LLM applications with optional stepwise debugging support.
"""

import json
import time
import uuid
import socket
import threading
import functools
from typing import Any, Dict, Optional, Callable
from contextlib import contextmanager
from dataclasses import dataclass, field
from queue import Queue

__version__ = "0.1.0"

# Auto-instrumentation modules
from . import integrations

# Global state
_collector_host = "localhost"
_collector_port = 8080
_debug_enabled = False
_debug_socket: Optional[socket.socket] = None
_debug_queue: Queue = Queue()
_paused_observations: Dict[str, threading.Event] = {}
_current_trace_id: Optional[str] = None
_observation_stack: list = []


@dataclass
class SourceLocation:
    file: str
    line: int
    column: int = 0


@dataclass
class PausedContext:
    function_name: str
    observation_type: str
    input: Any
    output: Optional[Any] = None
    parent_id: Optional[str] = None
    depth: int = 0
    source_location: Optional[SourceLocation] = None


def configure(
    host: str = "localhost",
    port: int = 8080,
    debug: bool = False
) -> None:
    """Configure the LLMTrace client."""
    global _collector_host, _collector_port, _debug_enabled
    _collector_host = host
    _collector_port = port
    _debug_enabled = debug

    if debug:
        _connect_debug_channel()


def _connect_debug_channel() -> None:
    """Connect to the debug control WebSocket."""
    global _debug_socket

    try:
        import websocket

        ws_url = f"ws://{_collector_host}:{_collector_port}/api/debug/control"
        _debug_socket = websocket.WebSocket()
        _debug_socket.connect(ws_url)

        # Start receiver thread
        thread = threading.Thread(target=_debug_receiver, daemon=True)
        thread.start()

        print(f"[LLMTrace] Debug channel connected to {ws_url}")
    except Exception as e:
        print(f"[LLMTrace] Failed to connect debug channel: {e}")
        _debug_socket = None


def _debug_receiver() -> None:
    """Receive debug commands from collector."""
    global _debug_socket

    while _debug_socket:
        try:
            msg = _debug_socket.recv()
            if msg:
                data = json.loads(msg)
                _handle_debug_message(data)
        except Exception as e:
            print(f"[LLMTrace] Debug receiver error: {e}")
            break


def _handle_debug_message(data: Dict) -> None:
    """Handle incoming debug messages."""
    msg_type = data.get("type")

    if msg_type == "Continue":
        obs_id = data.get("observation_id")
        if obs_id and obs_id in _paused_observations:
            _paused_observations[obs_id].set()
        elif obs_id is None:
            # Continue all
            for event in _paused_observations.values():
                event.set()

    elif msg_type == "StepOver":
        obs_id = data.get("observation_id")
        if obs_id and obs_id in _paused_observations:
            _paused_observations[obs_id].set()

    elif msg_type == "StepInto":
        obs_id = data.get("observation_id")
        if obs_id and obs_id in _paused_observations:
            _paused_observations[obs_id].set()

    elif msg_type == "ModifyAndRetry":
        obs_id = data.get("observation_id")
        new_input = data.get("new_input")
        if obs_id and obs_id in _paused_observations:
            # Store new input for retry
            _debug_queue.put(("modify", obs_id, new_input))
            _paused_observations[obs_id].set()


def _send_debug_event(event: Dict) -> None:
    """Send debug event to collector."""
    global _debug_socket

    if _debug_socket:
        try:
            _debug_socket.send(json.dumps(event))
        except Exception as e:
            print(f"[LLMTrace] Failed to send debug event: {e}")


def _send_to_collector(data: Dict) -> None:
    """Send trace data to collector via HTTP."""
    import http.client

    try:
        conn = http.client.HTTPConnection(_collector_host, _collector_port)
        conn.request(
            "POST",
            "/api/observations",
            json.dumps(data),
            {"Content-Type": "application/json"}
        )
        response = conn.getresponse()
        response.read()
        conn.close()
    except Exception as e:
        print(f"[LLMTrace] Failed to send to collector: {e}")


def _check_breakpoint(
    function_name: str,
    obs_type: str,
    phase: str,
    obs_id: str,
    trace_id: str,
    context: PausedContext
) -> bool:
    """Check if we should break and wait for continue."""
    global _debug_socket

    if not _debug_enabled or not _debug_socket:
        return False

    # Send pause event
    event = {
        "type": "PauseRequest",
        "observation_id": obs_id,
        "trace_id": trace_id,
        "function_name": function_name,
        "observation_type": obs_type,
        "phase": phase,
        "context": {
            "function_name": context.function_name,
            "observation_type": context.observation_type,
            "input": context.input,
            "output": context.output,
            "parent_id": context.parent_id,
            "depth": context.depth,
            "source_location": {
                "file": context.source_location.file,
                "line": context.source_location.line,
                "column": context.source_location.column
            } if context.source_location else None
        }
    }

    _send_debug_event(event)

    # Wait for continue
    wait_event = threading.Event()
    _paused_observations[obs_id] = wait_event

    print(f"[LLMTrace] Paused at {function_name} ({phase})")
    wait_event.wait()

    del _paused_observations[obs_id]
    return True


@contextmanager
def trace(
    name: str,
    user_id: Optional[str] = None,
    session_id: Optional[str] = None,
    tags: Optional[list] = None,
    metadata: Optional[Dict] = None
):
    """Create a new trace context."""
    global _current_trace_id

    trace_id = str(uuid.uuid4())
    _current_trace_id = trace_id
    start_time = time.time()

    trace_data = {
        "id": trace_id,
        "name": name,
        "user_id": user_id,
        "session_id": session_id,
        "tags": tags or [],
        "metadata": metadata or {},
        "created_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "public": False
    }

    _send_to_collector({"type": "trace", "data": trace_data})

    try:
        yield trace_id
    finally:
        duration = (time.time() - start_time) * 1000
        update_data = {
            "type": "trace_update",
            "id": trace_id,
            "duration": duration
        }
        _send_to_collector(update_data)
        _current_trace_id = None


def observation(
    name: Optional[str] = None,
    observation_type: str = "span",
    model: Optional[str] = None,
    metadata: Optional[Dict] = None
):
    """Decorator to trace a function as an observation."""
    def decorator(func: Callable) -> Callable:
        @functools.wraps(func)
        def wrapper(*args, **kwargs):
            obs_name = name or func.__name__
            obs_id = str(uuid.uuid4())
            trace_id = _current_trace_id or str(uuid.uuid4())
            parent_id = _observation_stack[-1] if _observation_stack else None
            depth = len(_observation_stack)

            # Get source location
            import inspect
            frame = inspect.currentframe()
            if frame and frame.f_back:
                source_loc = SourceLocation(
                    file=frame.f_back.f_code.co_filename,
                    line=frame.f_back.f_lineno
                )
            else:
                source_loc = None

            _observation_stack.append(obs_id)
            start_time = time.time()

            # Prepare input
            input_data = {
                "args": [str(a) for a in args],
                "kwargs": {k: str(v) for k, v in kwargs.items()}
            }

            # Check breakpoint before execution
            context = PausedContext(
                function_name=obs_name,
                observation_type=observation_type,
                input=input_data,
                parent_id=parent_id,
                depth=depth,
                source_location=source_loc
            )

            _check_breakpoint(
                obs_name,
                observation_type,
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
                    "name": obs_name,
                    "observation_type": observation_type,
                    "start_time": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                    "model": model,
                    "input": input_data,
                    "level": "DEFAULT",
                    "metadata": metadata or {}
                }
            }
            _send_to_collector(obs_data)

            try:
                result = func(*args, **kwargs)

                duration = (time.time() - start_time) * 1000

                # Update context with output
                context.output = str(result)[:1000] if result else None

                # Check breakpoint after execution
                _check_breakpoint(
                    obs_name,
                    observation_type,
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
                    "output": str(result)[:1000] if result else None,
                    "end_time": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                    "duration": duration
                }
                _send_to_collector(update_data)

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
                _send_to_collector(update_data)
                raise
            finally:
                _observation_stack.pop()

        return wrapper
    return decorator


def generation(
    name: Optional[str] = None,
    model: Optional[str] = None,
    metadata: Optional[Dict] = None
):
    """Decorator specifically for LLM generation calls."""
    return observation(
        name=name,
        observation_type="generation",
        model=model,
        metadata=metadata
    )


def span(
    name: Optional[str] = None,
    metadata: Optional[Dict] = None
):
    """Decorator for general spans."""
    return observation(
        name=name,
        observation_type="span",
        metadata=metadata
    )


# Convenience functions for manual instrumentation
class ManualObservation:
    """Context manager for manual observation tracking."""

    def __init__(
        self,
        name: str,
        observation_type: str = "span",
        model: Optional[str] = None,
        metadata: Optional[Dict] = None
    ):
        self.name = name
        self.observation_type = observation_type
        self.model = model
        self.metadata = metadata or {}
        self.obs_id = str(uuid.uuid4())
        self.trace_id = _current_trace_id or str(uuid.uuid4())
        self.parent_id = _observation_stack[-1] if _observation_stack else None
        self.depth = len(_observation_stack)
        self.start_time = 0.0
        self.input_data: Dict = {}
        self.output_data: Any = None

    def __enter__(self):
        global _observation_stack

        _observation_stack.append(self.obs_id)
        self.start_time = time.time()
        return self

    def set_input(self, data: Any) -> None:
        """Set the input data for this observation."""
        self.input_data = data

        # Send observation start
        obs_data = {
            "type": "observation",
            "data": {
                "id": self.obs_id,
                "trace_id": self.trace_id,
                "parent_observation_id": self.parent_id,
                "name": self.name,
                "observation_type": self.observation_type,
                "start_time": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                "model": self.model,
                "input": self.input_data,
                "level": "DEFAULT",
                "metadata": self.metadata
            }
        }
        _send_to_collector(obs_data)

        # Check breakpoint before
        context = PausedContext(
            function_name=self.name,
            observation_type=self.observation_type,
            input=self.input_data,
            parent_id=self.parent_id,
            depth=self.depth
        )

        _check_breakpoint(
            self.name,
            self.observation_type,
            "before",
            self.obs_id,
            self.trace_id,
            context
        )

    def set_output(self, data: Any) -> None:
        """Set the output data for this observation."""
        self.output_data = data

    def __exit__(self, exc_type, exc_val, exc_tb):
        global _observation_stack

        duration = (time.time() - self.start_time) * 1000

        # Check breakpoint after
        context = PausedContext(
            function_name=self.name,
            observation_type=self.observation_type,
            input=self.input_data,
            output=self.output_data,
            parent_id=self.parent_id,
            depth=self.depth
        )

        _check_breakpoint(
            self.name,
            self.observation_type,
            "after",
            self.obs_id,
            self.trace_id,
            context
        )

        # Send observation end
        update_data = {
            "type": "observation_update",
            "id": self.obs_id,
            "trace_id": self.trace_id,
            "output": self.output_data,
            "end_time": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            "duration": duration,
            "level": "ERROR" if exc_type else "DEFAULT",
            "status_message": str(exc_val) if exc_val else None
        }
        _send_to_collector(update_data)

        _observation_stack.pop()
        return False

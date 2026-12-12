# LLMTrace VS Code Extension

A VS Code extension for debugging LLM applications with stepwise execution, breakpoints, and live trace visualization.

## Overview

The LLMTrace VS Code extension integrates with the LLMTrace local collector to provide:

- **Stepwise Debugging**: Set breakpoints on `@observe` decorators, pause execution, inspect state
- **Modify & Retry**: Edit inputs mid-execution and retry observations
- **Live Trace View**: Real-time visualization of traces and observations
- **Inline Metrics**: CodeLens showing token counts, costs, and latency

## Architecture

```
┌─────────────────────┐     ┌──────────────────┐     ┌─────────────────┐
│   VS Code Extension │◄───►│  LLMTrace Local  │◄───►│  Python/TS Shim │
│                     │     │  Collector       │     │                 │
│  - Trace Explorer   │ WS  │                  │ nng │  - @observe     │
│  - Debug Adapter    │ +   │  - Debug API     │     │  - Debug hooks  │
│  - CodeLens         │ HTTP│  - Breakpoints   │     │  - Pause/Resume │
└─────────────────────┘     └──────────────────┘     └─────────────────┘
```

### Components

1. **VS Code Extension** (TypeScript)
   - Debug Adapter Protocol (DAP) implementation
   - Tree view for trace exploration
   - CodeLens provider for inline metrics
   - Webview panels for detailed inspection

2. **Collector Debug API** (Rust)
   - WebSocket endpoint for debug control
   - Breakpoint registry
   - Pause/resume state machine

3. **Enhanced Shim** (Python/TypeScript)
   - Debug channel connection
   - Breakpoint checking
   - Input modification support

## Debug Protocol

### WebSocket Endpoint

```
ws://localhost:8080/api/debug/control
```

### Message Types

#### Client → Collector (Commands)

```typescript
// Set a breakpoint
interface SetBreakpoint {
  type: "SetBreakpoint";
  id: string;                    // Unique breakpoint ID
  location: {
    type: "function";            // or "observation_type", "trace_name"
    value: string;               // Function name, observation type, etc.
  };
  condition?: string;            // Optional: "input.tokens > 1000"
  break_on: "before" | "after" | "both";
}

// Remove a breakpoint
interface RemoveBreakpoint {
  type: "RemoveBreakpoint";
  id: string;
}

// Continue execution
interface Continue {
  type: "Continue";
  observation_id?: string;       // If specified, continue only this observation
}

// Step over (complete current observation)
interface StepOver {
  type: "StepOver";
  observation_id: string;
}

// Step into (enter nested observations)
interface StepInto {
  type: "StepInto";
  observation_id: string;
}

// Modify input and retry
interface ModifyAndRetry {
  type: "ModifyAndRetry";
  observation_id: string;
  new_input: any;                // Modified input data
}

// Request current state
interface Inspect {
  type: "Inspect";
  observation_id: string;
}

// List all breakpoints
interface ListBreakpoints {
  type: "ListBreakpoints";
}
```

#### Collector → Client (Events)

```typescript
// Execution paused at breakpoint
interface Paused {
  type: "Paused";
  observation_id: string;
  trace_id: string;
  reason: "breakpoint" | "step" | "exception";
  breakpoint_id?: string;
  phase: "before" | "after";
  context: {
    function_name: string;
    observation_type: string;
    input: any;
    output?: any;                // Only if phase is "after"
    parent_id?: string;
    depth: number;
    source_location?: {
      file: string;
      line: number;
      column: number;
    };
  };
}

// Execution resumed
interface Resumed {
  type: "Resumed";
  observation_id: string;
}

// Observation completed
interface ObservationComplete {
  type: "ObservationComplete";
  observation_id: string;
  trace_id: string;
  output: any;
  metrics: {
    duration_ms: number;
    input_tokens?: number;
    output_tokens?: number;
    cost?: number;
  };
}

// Breakpoint hit confirmation
interface BreakpointSet {
  type: "BreakpointSet";
  id: string;
  resolved: boolean;
  location: any;
}

// Error during debugging
interface DebugError {
  type: "DebugError";
  message: string;
  observation_id?: string;
}

// Live observation stream (existing, extended)
interface ObservationEvent {
  type: "ObservationEvent";
  event: "started" | "updated" | "completed";
  observation: Observation;
}
```

## Python Shim Integration

### Enhanced @observe Decorator

```python
from llmtrace import observe, DebugChannel

# Initialize with debug support
debug = DebugChannel("localhost", 8080)

@observe(breakpoint=True)  # Always break
async def my_function(prompt: str):
    return await llm.generate(prompt)

@observe(break_before=True)  # Break before execution
async def preprocess(data):
    return transform(data)

@observe(break_after=True)  # Break after execution
async def postprocess(result):
    return format(result)

@observe(break_condition="len(prompt) > 1000")  # Conditional break
async def large_prompt_handler(prompt: str):
    return await llm.generate(prompt)
```

### Debug Channel Implementation

```python
class DebugChannel:
    def __init__(self, host: str, port: int):
        self.ws_url = f"ws://{host}:{port}/api/debug/shim"
        self._paused = {}
        self._modified_inputs = {}

    async def check_breakpoint(self, obs_id: str, phase: str, context: dict) -> bool:
        """Check if we should pause at this point."""
        await self.send({
            "type": "CheckBreakpoint",
            "observation_id": obs_id,
            "phase": phase,
            "context": context
        })

        response = await self.receive()
        if response["type"] == "Pause":
            self._paused[obs_id] = True
            return True
        return False

    async def wait_for_continue(self, obs_id: str) -> dict:
        """Wait for continue command, return any modified input."""
        while self._paused.get(obs_id):
            msg = await self.receive()
            if msg["type"] == "Continue" and msg.get("observation_id") == obs_id:
                self._paused[obs_id] = False
                return msg.get("modified_input")
            elif msg["type"] == "ModifyAndRetry":
                return {"retry": True, "input": msg["new_input"]}
        return None
```

### Integration with Existing Tracer

```python
# In tracer.py
class Tracer:
    def __init__(self, collector_url: str, debug_enabled: bool = False):
        self.collector_url = collector_url
        self.debug_channel = DebugChannel(collector_url) if debug_enabled else None

    async def _execute_observed(self, fn, args, kwargs, observation):
        # Before execution
        if self.debug_channel:
            should_pause = await self.debug_channel.check_breakpoint(
                observation.id, "before",
                {"input": observation.input, "function": fn.__name__}
            )
            if should_pause:
                result = await self.debug_channel.wait_for_continue(observation.id)
                if result and result.get("retry"):
                    kwargs = result["input"]

        # Execute
        output = await fn(*args, **kwargs)

        # After execution
        if self.debug_channel:
            should_pause = await self.debug_channel.check_breakpoint(
                observation.id, "after",
                {"input": observation.input, "output": output, "function": fn.__name__}
            )
            if should_pause:
                result = await self.debug_channel.wait_for_continue(observation.id)
                if result and result.get("retry"):
                    # Retry with modified input
                    output = await fn(*args, **result["input"])

        return output
```

## VS Code Extension Structure

```
llmtrace-vscode/
├── package.json              # Extension manifest
├── tsconfig.json
├── src/
│   ├── extension.ts          # Entry point, activation
│   ├── debugAdapter.ts       # DAP implementation
│   ├── debugProtocol.ts      # Protocol types
│   ├── traceExplorer.ts      # Tree view provider
│   ├── breakpointManager.ts  # Breakpoint handling
│   ├── codeLensProvider.ts   # Inline metrics
│   ├── webviewPanel.ts       # Detail views
│   └── collector.ts          # Collector communication
├── media/
│   ├── icons/
│   └── webview/
└── test/
```

### package.json Configuration

```json
{
  "name": "llmtrace",
  "displayName": "LLMTrace Debugger",
  "description": "Debug LLM applications with stepwise execution",
  "version": "0.1.0",
  "engines": {
    "vscode": "^1.80.0"
  },
  "categories": ["Debuggers"],
  "activationEvents": [
    "onDebugResolve:llmtrace",
    "onCommand:llmtrace.startDebugging"
  ],
  "main": "./out/extension.js",
  "contributes": {
    "debuggers": [{
      "type": "llmtrace",
      "label": "LLMTrace",
      "program": "./out/debugAdapter.js",
      "runtime": "node",
      "configurationAttributes": {
        "launch": {
          "properties": {
            "collectorUrl": {
              "type": "string",
              "description": "LLMTrace collector URL",
              "default": "http://localhost:8080"
            },
            "program": {
              "type": "string",
              "description": "Python/Node script to debug"
            }
          }
        }
      },
      "initialConfigurations": [{
        "type": "llmtrace",
        "request": "launch",
        "name": "Debug LLM Application",
        "collectorUrl": "http://localhost:8080",
        "program": "${file}"
      }]
    }],
    "views": {
      "debug": [{
        "id": "llmtraceTraces",
        "name": "LLM Traces"
      }]
    },
    "commands": [
      {
        "command": "llmtrace.startDebugging",
        "title": "Start LLMTrace Debugging"
      },
      {
        "command": "llmtrace.setBreakpoint",
        "title": "Set LLM Breakpoint"
      },
      {
        "command": "llmtrace.modifyAndRetry",
        "title": "Modify Input and Retry"
      }
    ],
    "menus": {
      "editor/context": [{
        "command": "llmtrace.setBreakpoint",
        "when": "editorLangId == python || editorLangId == typescript"
      }]
    }
  }
}
```

### Debug Adapter Implementation

```typescript
// debugAdapter.ts
import {
  DebugSession,
  InitializedEvent,
  StoppedEvent,
  Thread,
  StackFrame,
  Scope,
  Variable
} from '@vscode/debugadapter';
import { DebugProtocol } from '@vscode/debugprotocol';
import WebSocket from 'ws';

interface LaunchRequestArguments extends DebugProtocol.LaunchRequestArguments {
  collectorUrl: string;
  program: string;
}

export class LLMTraceDebugSession extends DebugSession {
  private ws: WebSocket | null = null;
  private breakpoints: Map<string, any> = new Map();
  private pausedObservations: Map<string, any> = new Map();
  private threadId = 1;

  protected initializeRequest(
    response: DebugProtocol.InitializeResponse
  ): void {
    response.body = {
      supportsConfigurationDoneRequest: true,
      supportsEvaluateForHovers: true,
      supportsStepBack: false,
      supportsDataBreakpoints: false,
      supportsCompletionsRequest: false,
      supportsCancelRequest: false,
      supportsBreakpointLocationsRequest: true,
      supportsRestartRequest: true,
    };

    this.sendResponse(response);
    this.sendEvent(new InitializedEvent());
  }

  protected async launchRequest(
    response: DebugProtocol.LaunchResponse,
    args: LaunchRequestArguments
  ): Promise<void> {
    // Connect to collector debug endpoint
    const wsUrl = args.collectorUrl.replace('http', 'ws') + '/api/debug/control';

    this.ws = new WebSocket(wsUrl);

    this.ws.on('message', (data) => {
      const msg = JSON.parse(data.toString());
      this.handleCollectorMessage(msg);
    });

    this.ws.on('open', () => {
      // Launch the program (could spawn process or attach)
      this.sendResponse(response);
    });

    this.ws.on('error', (err) => {
      this.sendErrorResponse(response, 1, `Failed to connect: ${err.message}`);
    });
  }

  private handleCollectorMessage(msg: any): void {
    switch (msg.type) {
      case 'Paused':
        this.pausedObservations.set(msg.observation_id, msg);
        this.sendEvent(new StoppedEvent(
          msg.reason,
          this.threadId,
          msg.breakpoint_id
        ));
        break;

      case 'Resumed':
        this.pausedObservations.delete(msg.observation_id);
        break;

      case 'ObservationComplete':
        // Update trace explorer
        break;
    }
  }

  protected setBreakPointsRequest(
    response: DebugProtocol.SetBreakpointsResponse,
    args: DebugProtocol.SetBreakpointsArguments
  ): void {
    const breakpoints: DebugProtocol.Breakpoint[] = [];

    for (const bp of args.breakpoints || []) {
      const id = `${args.source.path}:${bp.line}`;

      // Send to collector
      this.ws?.send(JSON.stringify({
        type: 'SetBreakpoint',
        id,
        location: {
          type: 'source',
          file: args.source.path,
          line: bp.line
        },
        break_on: 'both'
      }));

      breakpoints.push({
        id: this.breakpoints.size,
        verified: true,
        line: bp.line
      });

      this.breakpoints.set(id, bp);
    }

    response.body = { breakpoints };
    this.sendResponse(response);
  }

  protected continueRequest(
    response: DebugProtocol.ContinueResponse,
    args: DebugProtocol.ContinueArguments
  ): void {
    // Get the paused observation
    const paused = Array.from(this.pausedObservations.values())[0];

    if (paused) {
      this.ws?.send(JSON.stringify({
        type: 'Continue',
        observation_id: paused.observation_id
      }));
    }

    this.sendResponse(response);
  }

  protected nextRequest(
    response: DebugProtocol.NextResponse,
    args: DebugProtocol.NextArguments
  ): void {
    const paused = Array.from(this.pausedObservations.values())[0];

    if (paused) {
      this.ws?.send(JSON.stringify({
        type: 'StepOver',
        observation_id: paused.observation_id
      }));
    }

    this.sendResponse(response);
  }

  protected threadsRequest(response: DebugProtocol.ThreadsResponse): void {
    response.body = {
      threads: [new Thread(this.threadId, 'LLM Execution')]
    };
    this.sendResponse(response);
  }

  protected stackTraceRequest(
    response: DebugProtocol.StackTraceResponse,
    args: DebugProtocol.StackTraceArguments
  ): void {
    const frames: StackFrame[] = [];

    // Build stack from observation hierarchy
    for (const [id, obs] of this.pausedObservations) {
      const frame = new StackFrame(
        parseInt(id, 16),
        obs.context.function_name,
        this.createSource(obs.context.source_location?.file || ''),
        obs.context.source_location?.line || 0
      );
      frames.push(frame);
    }

    response.body = {
      stackFrames: frames,
      totalFrames: frames.length
    };
    this.sendResponse(response);
  }

  protected scopesRequest(
    response: DebugProtocol.ScopesResponse,
    args: DebugProtocol.ScopesArguments
  ): void {
    response.body = {
      scopes: [
        new Scope('Input', 1, false),
        new Scope('Output', 2, false),
        new Scope('Metrics', 3, false)
      ]
    };
    this.sendResponse(response);
  }

  protected variablesRequest(
    response: DebugProtocol.VariablesResponse,
    args: DebugProtocol.VariablesArguments
  ): void {
    const variables: Variable[] = [];
    const paused = Array.from(this.pausedObservations.values())[0];

    if (paused) {
      if (args.variablesReference === 1) {
        // Input scope
        variables.push(...this.objectToVariables(paused.context.input));
      } else if (args.variablesReference === 2) {
        // Output scope
        if (paused.context.output) {
          variables.push(...this.objectToVariables(paused.context.output));
        }
      } else if (args.variablesReference === 3) {
        // Metrics scope
        variables.push(
          { name: 'observation_id', value: paused.observation_id, variablesReference: 0 },
          { name: 'phase', value: paused.phase, variablesReference: 0 },
          { name: 'depth', value: String(paused.context.depth), variablesReference: 0 }
        );
      }
    }

    response.body = { variables };
    this.sendResponse(response);
  }

  private objectToVariables(obj: any): Variable[] {
    if (typeof obj !== 'object' || obj === null) {
      return [{ name: 'value', value: String(obj), variablesReference: 0 }];
    }

    return Object.entries(obj).map(([key, value]) => ({
      name: key,
      value: typeof value === 'object' ? JSON.stringify(value) : String(value),
      variablesReference: 0
    }));
  }

  // Custom command: Modify and Retry
  protected customRequest(
    command: string,
    response: DebugProtocol.Response,
    args: any
  ): void {
    if (command === 'modifyAndRetry') {
      const paused = Array.from(this.pausedObservations.values())[0];

      if (paused) {
        this.ws?.send(JSON.stringify({
          type: 'ModifyAndRetry',
          observation_id: paused.observation_id,
          new_input: args.newInput
        }));
      }
    }

    this.sendResponse(response);
  }
}
```

### Trace Explorer Tree View

```typescript
// traceExplorer.ts
import * as vscode from 'vscode';

interface TraceNode {
  id: string;
  name: string;
  type: 'trace' | 'observation';
  status: 'running' | 'completed' | 'error' | 'paused';
  children: TraceNode[];
  data: any;
}

export class TraceExplorerProvider implements vscode.TreeDataProvider<TraceNode> {
  private _onDidChangeTreeData = new vscode.EventEmitter<TraceNode | undefined>();
  readonly onDidChangeTreeData = this._onDidChangeTreeData.event;

  private traces: Map<string, TraceNode> = new Map();
  private ws: WebSocket | null = null;

  constructor(collectorUrl: string) {
    this.connect(collectorUrl);
  }

  private connect(collectorUrl: string): void {
    const wsUrl = collectorUrl.replace('http', 'ws') + '/api/live/tail';
    this.ws = new WebSocket(wsUrl);

    this.ws.on('message', (data) => {
      const msg = JSON.parse(data.toString());
      this.handleEvent(msg);
    });
  }

  private handleEvent(msg: any): void {
    if (msg.type === 'observation') {
      this.updateObservation(msg.data);
      this._onDidChangeTreeData.fire(undefined);
    }
  }

  private updateObservation(obs: any): void {
    // Update tree structure
    const traceNode = this.traces.get(obs.trace_id) || {
      id: obs.trace_id,
      name: obs.trace_name || obs.trace_id.substring(0, 8),
      type: 'trace',
      status: 'running',
      children: [],
      data: {}
    };

    // Add or update observation
    const obsNode: TraceNode = {
      id: obs.id,
      name: obs.name || obs.observation_type,
      type: 'observation',
      status: obs.end_time ? 'completed' : 'running',
      children: [],
      data: obs
    };

    // Handle hierarchy
    if (obs.parent_observation_id) {
      const parent = this.findNode(traceNode, obs.parent_observation_id);
      if (parent) {
        parent.children.push(obsNode);
      }
    } else {
      traceNode.children.push(obsNode);
    }

    this.traces.set(obs.trace_id, traceNode);
  }

  private findNode(root: TraceNode, id: string): TraceNode | null {
    if (root.id === id) return root;
    for (const child of root.children) {
      const found = this.findNode(child, id);
      if (found) return found;
    }
    return null;
  }

  getTreeItem(element: TraceNode): vscode.TreeItem {
    const item = new vscode.TreeItem(
      element.name,
      element.children.length > 0
        ? vscode.TreeItemCollapsibleState.Expanded
        : vscode.TreeItemCollapsibleState.None
    );

    item.contextValue = element.type;
    item.description = element.status;

    // Icons based on status
    if (element.status === 'paused') {
      item.iconPath = new vscode.ThemeIcon('debug-pause');
    } else if (element.status === 'running') {
      item.iconPath = new vscode.ThemeIcon('sync~spin');
    } else if (element.status === 'error') {
      item.iconPath = new vscode.ThemeIcon('error');
    } else {
      item.iconPath = new vscode.ThemeIcon('check');
    }

    return item;
  }

  getChildren(element?: TraceNode): TraceNode[] {
    if (!element) {
      return Array.from(this.traces.values());
    }
    return element.children;
  }
}
```

### CodeLens Provider

```typescript
// codeLensProvider.ts
import * as vscode from 'vscode';

export class LLMTraceCodeLensProvider implements vscode.CodeLensProvider {
  private metrics: Map<string, any> = new Map();

  provideCodeLenses(document: vscode.TextDocument): vscode.CodeLens[] {
    const lenses: vscode.CodeLens[] = [];
    const text = document.getText();

    // Find @observe decorators
    const regex = /@(?:langfuse\.)?observe\s*\([^)]*\)\s*(?:async\s+)?def\s+(\w+)/g;
    let match;

    while ((match = regex.exec(text)) !== null) {
      const functionName = match[1];
      const line = document.positionAt(match.index).line;
      const range = new vscode.Range(line, 0, line, 0);

      // Get metrics for this function
      const key = `${document.fileName}:${functionName}`;
      const stats = this.metrics.get(key);

      if (stats) {
        // Show metrics
        lenses.push(new vscode.CodeLens(range, {
          title: `⏱ ${stats.latency}ms | 🪙 ${stats.tokens} tok | 💰 $${stats.cost.toFixed(4)}`,
          command: 'llmtrace.showObservationDetails',
          arguments: [key]
        }));
      }

      // Always show debug action
      lenses.push(new vscode.CodeLens(range, {
        title: '🔍 Debug',
        command: 'llmtrace.setBreakpointOnFunction',
        arguments: [functionName]
      }));
    }

    return lenses;
  }

  updateMetrics(functionKey: string, stats: any): void {
    this.metrics.set(functionKey, stats);
  }
}
```

## Collector Debug API Implementation

### Rust Extensions to Local Mode

```rust
// src/modes/debug.rs

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{broadcast, RwLock};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Breakpoint {
    pub id: String,
    pub location: BreakpointLocation,
    pub condition: Option<String>,
    pub break_on: BreakOn,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum BreakpointLocation {
    #[serde(rename = "function")]
    Function { value: String },
    #[serde(rename = "observation_type")]
    ObservationType { value: String },
    #[serde(rename = "source")]
    Source { file: String, line: u32 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BreakOn {
    Before,
    After,
    Both,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum DebugCommand {
    SetBreakpoint(Breakpoint),
    RemoveBreakpoint { id: String },
    Continue { observation_id: Option<String> },
    StepOver { observation_id: String },
    StepInto { observation_id: String },
    ModifyAndRetry { observation_id: String, new_input: serde_json::Value },
    Inspect { observation_id: String },
    ListBreakpoints,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum DebugEvent {
    Paused {
        observation_id: String,
        trace_id: String,
        reason: String,
        breakpoint_id: Option<String>,
        phase: String,
        context: PausedContext,
    },
    Resumed {
        observation_id: String,
    },
    BreakpointSet {
        id: String,
        resolved: bool,
    },
    BreakpointList {
        breakpoints: Vec<Breakpoint>,
    },
    DebugError {
        message: String,
        observation_id: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PausedContext {
    pub function_name: String,
    pub observation_type: String,
    pub input: serde_json::Value,
    pub output: Option<serde_json::Value>,
    pub parent_id: Option<String>,
    pub depth: u32,
    pub source_location: Option<SourceLocation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceLocation {
    pub file: String,
    pub line: u32,
    pub column: u32,
}

pub struct DebugController {
    breakpoints: Arc<RwLock<HashMap<String, Breakpoint>>>,
    paused_observations: Arc<RwLock<HashMap<String, PausedContext>>>,
    event_tx: broadcast::Sender<DebugEvent>,
    command_tx: broadcast::Sender<DebugCommand>,
}

impl DebugController {
    pub fn new() -> Self {
        let (event_tx, _) = broadcast::channel(1000);
        let (command_tx, _) = broadcast::channel(1000);

        Self {
            breakpoints: Arc::new(RwLock::new(HashMap::new())),
            paused_observations: Arc::new(RwLock::new(HashMap::new())),
            event_tx,
            command_tx,
        }
    }

    pub async fn handle_command(&self, cmd: DebugCommand) -> Result<(), String> {
        match cmd {
            DebugCommand::SetBreakpoint(bp) => {
                let id = bp.id.clone();
                self.breakpoints.write().await.insert(id.clone(), bp);
                self.event_tx.send(DebugEvent::BreakpointSet {
                    id,
                    resolved: true,
                }).ok();
            }

            DebugCommand::RemoveBreakpoint { id } => {
                self.breakpoints.write().await.remove(&id);
            }

            DebugCommand::Continue { observation_id } => {
                if let Some(obs_id) = observation_id {
                    self.paused_observations.write().await.remove(&obs_id);
                    self.event_tx.send(DebugEvent::Resumed {
                        observation_id: obs_id,
                    }).ok();
                } else {
                    // Continue all
                    let mut paused = self.paused_observations.write().await;
                    for obs_id in paused.keys().cloned().collect::<Vec<_>>() {
                        self.event_tx.send(DebugEvent::Resumed {
                            observation_id: obs_id.clone(),
                        }).ok();
                    }
                    paused.clear();
                }

                // Forward to shim
                self.command_tx.send(cmd).ok();
            }

            DebugCommand::ModifyAndRetry { observation_id, new_input } => {
                // Forward to shim with modified input
                self.command_tx.send(DebugCommand::ModifyAndRetry {
                    observation_id,
                    new_input,
                }).ok();
            }

            DebugCommand::ListBreakpoints => {
                let bps: Vec<_> = self.breakpoints.read().await.values().cloned().collect();
                self.event_tx.send(DebugEvent::BreakpointList {
                    breakpoints: bps,
                }).ok();
            }

            _ => {
                self.command_tx.send(cmd).ok();
            }
        }

        Ok(())
    }

    pub async fn check_breakpoint(
        &self,
        function_name: &str,
        obs_type: &str,
        phase: &str,
    ) -> Option<String> {
        let breakpoints = self.breakpoints.read().await;

        for (id, bp) in breakpoints.iter() {
            if !bp.enabled {
                continue;
            }

            let matches = match &bp.location {
                BreakpointLocation::Function { value } => value == function_name,
                BreakpointLocation::ObservationType { value } => value == obs_type,
                BreakpointLocation::Source { .. } => false, // Handle separately
            };

            let phase_matches = match bp.break_on {
                BreakOn::Before => phase == "before",
                BreakOn::After => phase == "after",
                BreakOn::Both => true,
            };

            if matches && phase_matches {
                return Some(id.clone());
            }
        }

        None
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<DebugEvent> {
        self.event_tx.subscribe()
    }

    pub fn subscribe_commands(&self) -> broadcast::Receiver<DebugCommand> {
        self.command_tx.subscribe()
    }
}
```

### WebSocket Handler

```rust
// Add to src/modes/local.rs

async fn debug_control_ws(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_debug_socket(socket, state))
}

async fn handle_debug_socket(socket: WebSocket, state: AppState) {
    let (mut sender, mut receiver) = socket.split();

    // Subscribe to debug events
    let mut event_rx = state.debug_controller.subscribe_events();

    // Send events to client
    let send_task = tokio::spawn(async move {
        while let Ok(event) = event_rx.recv().await {
            let msg = serde_json::to_string(&event).unwrap();
            if sender.send(Message::Text(msg)).await.is_err() {
                break;
            }
        }
    });

    // Receive commands from client
    let debug_controller = state.debug_controller.clone();
    let recv_task = tokio::spawn(async move {
        while let Some(Ok(Message::Text(text))) = receiver.next().await {
            if let Ok(cmd) = serde_json::from_str::<DebugCommand>(&text) {
                debug_controller.handle_command(cmd).await.ok();
            }
        }
    });

    tokio::select! {
        _ = send_task => {},
        _ = recv_task => {},
    }
}
```

## Usage Example

### launch.json

```json
{
  "version": "0.2.0",
  "configurations": [
    {
      "type": "llmtrace",
      "request": "launch",
      "name": "Debug LLM App",
      "collectorUrl": "http://localhost:8080",
      "program": "${workspaceFolder}/my_llm_app.py"
    }
  ]
}
```

### Workflow

1. Start LLMTrace collector:
   ```bash
   ./target/release/llmtrace local --storage ./debug.db --ui-port 8080
   ```

2. Open VS Code with the extension installed

3. Set breakpoints by clicking on `@observe` decorators

4. Press F5 to start debugging

5. When execution pauses:
   - Inspect input/output in Variables panel
   - Modify input in Debug Console
   - Click Continue or Step Over

6. View live trace tree in sidebar

## Implementation Phases

### Phase 1: Basic Extension + Live View (Week 1)
- [ ] VS Code extension scaffold
- [ ] Trace explorer tree view
- [ ] Connect to existing `/api/live/tail`
- [ ] Basic navigation

### Phase 2: Debug Protocol + Collector (Week 2)
- [ ] Debug WebSocket endpoint in collector
- [ ] Breakpoint registry
- [ ] Pause/resume state machine
- [ ] Debug adapter basics

### Phase 3: Python Shim Integration (Week 3)
- [ ] Debug channel in shim
- [ ] Breakpoint checking
- [ ] Pause/resume hooks
- [ ] Input modification

### Phase 4: Full DAP + CodeLens (Week 4)
- [ ] Complete DAP implementation
- [ ] Variables, stack traces
- [ ] CodeLens metrics
- [ ] Modify & retry UI

### Phase 5: Polish + TypeScript Support (Week 5)
- [ ] TypeScript shim support
- [ ] Error handling
- [ ] Performance optimization
- [ ] Documentation

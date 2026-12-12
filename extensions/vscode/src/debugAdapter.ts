import {
  DebugSession,
  InitializedEvent,
  StoppedEvent,
  TerminatedEvent,
  Thread,
  StackFrame,
  Scope,
  Source,
  OutputEvent
} from '@vscode/debugadapter';
import { DebugProtocol } from '@vscode/debugprotocol';
import WebSocket from 'ws';
import { DebugCommand, DebugEvent, PausedContext } from './types';

interface LaunchRequestArguments extends DebugProtocol.LaunchRequestArguments {
  collectorUrl: string;
  program?: string;
}

interface PausedObservation {
  observationId: string;
  traceId: string;
  context: PausedContext;
  breakpointId?: string;
  phase: string;
}

export class LLMTraceDebugSession extends DebugSession {
  private ws: WebSocket | null = null;
  private breakpoints: Map<number, DebugProtocol.Breakpoint> = new Map();
  private breakpointCounter = 0;
  private pausedObservations: Map<string, PausedObservation> = new Map();
  private variableHandles = new Map<number, any>();
  private variableHandleCounter = 1000;
  private threadId = 1;

  public constructor() {
    super();

    // Configure line and column numbers
    this.setDebuggerLinesStartAt1(true);
    this.setDebuggerColumnsStartAt1(true);
  }

  protected initializeRequest(
    response: DebugProtocol.InitializeResponse,
    args: DebugProtocol.InitializeRequestArguments
  ): void {
    response.body = response.body || {};

    // Capabilities
    response.body.supportsConfigurationDoneRequest = true;
    response.body.supportsEvaluateForHovers = true;
    response.body.supportsStepBack = false;
    response.body.supportsDataBreakpoints = false;
    response.body.supportsCompletionsRequest = false;
    response.body.supportsCancelRequest = false;
    response.body.supportsBreakpointLocationsRequest = false;
    response.body.supportsRestartRequest = true;
    response.body.supportsExceptionOptions = false;
    response.body.supportsValueFormattingOptions = false;
    response.body.supportsExceptionInfoRequest = false;
    response.body.supportTerminateDebuggee = true;
    response.body.supportsDelayedStackTraceLoading = false;
    response.body.supportsLoadedSourcesRequest = false;
    response.body.supportsLogPoints = false;
    response.body.supportsTerminateThreadsRequest = false;
    response.body.supportsSetExpression = false;
    response.body.supportsTerminateRequest = true;
    response.body.supportsReadMemoryRequest = false;
    response.body.supportsWriteMemoryRequest = false;
    response.body.supportsDisassembleRequest = false;

    this.sendResponse(response);
    this.sendEvent(new InitializedEvent());
  }

  protected async launchRequest(
    response: DebugProtocol.LaunchResponse,
    args: LaunchRequestArguments
  ): Promise<void> {
    const collectorUrl = args.collectorUrl || 'http://localhost:8080';
    const wsUrl = collectorUrl.replace('http', 'ws') + '/api/debug/control';

    try {
      await this.connectToCollector(wsUrl);
      this.sendEvent(new OutputEvent(`Connected to LLMTrace at ${collectorUrl}\n`, 'console'));
      this.sendResponse(response);
    } catch (error) {
      this.sendErrorResponse(response, 1, `Failed to connect to collector: ${error}`);
    }
  }

  private connectToCollector(wsUrl: string): Promise<void> {
    return new Promise((resolve, reject) => {
      this.ws = new WebSocket(wsUrl);

      this.ws.on('open', () => {
        resolve();
      });

      this.ws.on('message', (data) => {
        try {
          const event = JSON.parse(data.toString()) as DebugEvent | { type: string };
          this.handleDebugEvent(event);
        } catch (err) {
          this.sendEvent(new OutputEvent(`Failed to parse message: ${err}\n`, 'stderr'));
        }
      });

      this.ws.on('error', (err) => {
        reject(err);
      });

      this.ws.on('close', () => {
        this.sendEvent(new TerminatedEvent());
      });
    });
  }

  private handleDebugEvent(event: any): void {
    switch (event.type) {
      case 'connected':
        this.sendEvent(new OutputEvent('Debug control connected\n', 'console'));
        break;

      case 'Paused':
        this.handlePaused(event);
        break;

      case 'Resumed':
        this.pausedObservations.delete(event.observation_id);
        break;

      case 'BreakpointSet':
        this.sendEvent(new OutputEvent(`Breakpoint ${event.id} set\n`, 'console'));
        break;

      case 'ObservationComplete':
        this.sendEvent(new OutputEvent(
          `Observation ${event.observation_id} completed (${event.metrics.duration_ms}ms)\n`,
          'console'
        ));
        break;

      case 'DebugError':
        this.sendEvent(new OutputEvent(`Debug error: ${event.message}\n`, 'stderr'));
        break;
    }
  }

  private handlePaused(event: any): void {
    const paused: PausedObservation = {
      observationId: event.observation_id,
      traceId: event.trace_id,
      context: event.context,
      breakpointId: event.breakpoint_id,
      phase: event.phase
    };

    this.pausedObservations.set(event.observation_id, paused);

    // Send stopped event to VS Code
    const stoppedEvent = new StoppedEvent(
      event.reason === 'breakpoint' ? 'breakpoint' : 'step',
      this.threadId
    );
    this.sendEvent(stoppedEvent);

    // Output info
    this.sendEvent(new OutputEvent(
      `Paused at ${event.context.function_name} (${event.phase})\n`,
      'console'
    ));
  }

  protected configurationDoneRequest(
    response: DebugProtocol.ConfigurationDoneResponse,
    args: DebugProtocol.ConfigurationDoneArguments
  ): void {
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
    let frameId = 0;

    // Build stack from paused observations (most recent first)
    for (const [id, paused] of this.pausedObservations) {
      const ctx = paused.context;

      let source: Source | undefined;
      if (ctx.source_location) {
        source = new Source(
          ctx.source_location.file.split('/').pop() || 'unknown',
          ctx.source_location.file
        );
      }

      const frame = new StackFrame(
        frameId++,
        `${ctx.function_name} [${ctx.observation_type}]`,
        source,
        ctx.source_location?.line || 0,
        ctx.source_location?.column || 0
      );

      frames.push(frame);
    }

    // If no paused observations, show placeholder
    if (frames.length === 0) {
      frames.push(new StackFrame(0, 'No active observation', undefined, 0, 0));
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
    const scopes: Scope[] = [];

    // Get the paused observation for this frame
    const paused = Array.from(this.pausedObservations.values())[args.frameId];

    if (paused) {
      // Create variable handles for input and output
      const inputHandle = this.variableHandleCounter++;
      const outputHandle = this.variableHandleCounter++;
      const metricsHandle = this.variableHandleCounter++;

      this.variableHandles.set(inputHandle, { type: 'input', data: paused.context.input });
      this.variableHandles.set(outputHandle, { type: 'output', data: paused.context.output });
      this.variableHandles.set(metricsHandle, {
        type: 'metrics',
        data: {
          observation_id: paused.observationId,
          trace_id: paused.traceId,
          function_name: paused.context.function_name,
          observation_type: paused.context.observation_type,
          phase: paused.phase,
          depth: paused.context.depth
        }
      });

      scopes.push(new Scope('Input', inputHandle, false));
      scopes.push(new Scope('Output', outputHandle, false));
      scopes.push(new Scope('Metrics', metricsHandle, false));
    }

    response.body = { scopes };
    this.sendResponse(response);
  }

  protected variablesRequest(
    response: DebugProtocol.VariablesResponse,
    args: DebugProtocol.VariablesArguments
  ): void {
    const variables: DebugProtocol.Variable[] = [];
    const handle = this.variableHandles.get(args.variablesReference);

    if (handle && handle.data) {
      const data = handle.data;

      if (typeof data === 'object' && data !== null) {
        for (const [key, value] of Object.entries(data)) {
          let displayValue: string;
          let variablesReference = 0;

          if (typeof value === 'object' && value !== null) {
            displayValue = JSON.stringify(value).substring(0, 100);
            if (displayValue.length >= 100) {
              displayValue += '...';
            }
            // Create nested handle for expandable objects
            const nestedHandle = this.variableHandleCounter++;
            this.variableHandles.set(nestedHandle, { type: 'nested', data: value });
            variablesReference = nestedHandle;
          } else {
            displayValue = String(value);
          }

          variables.push({
            name: key,
            value: displayValue,
            variablesReference
          });
        }
      } else {
        variables.push({
          name: 'value',
          value: String(data),
          variablesReference: 0
        });
      }
    }

    response.body = { variables };
    this.sendResponse(response);
  }

  protected setBreakPointsRequest(
    response: DebugProtocol.SetBreakpointsResponse,
    args: DebugProtocol.SetBreakpointsArguments
  ): void {
    const breakpoints: DebugProtocol.Breakpoint[] = [];
    const path = args.source.path || '';

    for (const bp of args.breakpoints || []) {
      const id = this.breakpointCounter++;
      const bpId = `${path}:${bp.line}`;

      // Send breakpoint to collector
      if (this.ws && this.ws.readyState === WebSocket.OPEN) {
        const cmd: DebugCommand = {
          type: 'SetBreakpoint',
          breakpoint: {
            id: bpId,
            location: {
              type: 'source',
              file: path,
              line: bp.line
            },
            breakOn: 'both',
            enabled: true
          }
        };
        this.ws.send(JSON.stringify(cmd));
      }

      const breakpoint: DebugProtocol.Breakpoint = {
        id,
        verified: true,
        line: bp.line,
        source: args.source
      };

      breakpoints.push(breakpoint);
      this.breakpoints.set(id, breakpoint);
    }

    response.body = { breakpoints };
    this.sendResponse(response);
  }

  protected continueRequest(
    response: DebugProtocol.ContinueResponse,
    args: DebugProtocol.ContinueArguments
  ): void {
    // Get the first paused observation
    const paused = Array.from(this.pausedObservations.values())[0];

    if (paused && this.ws && this.ws.readyState === WebSocket.OPEN) {
      const cmd: DebugCommand = {
        type: 'Continue',
        observation_id: paused.observationId
      };
      this.ws.send(JSON.stringify(cmd));
    }

    response.body = { allThreadsContinued: true };
    this.sendResponse(response);
  }

  protected nextRequest(
    response: DebugProtocol.NextResponse,
    args: DebugProtocol.NextArguments
  ): void {
    // Step over - continue this observation
    const paused = Array.from(this.pausedObservations.values())[0];

    if (paused && this.ws && this.ws.readyState === WebSocket.OPEN) {
      const cmd: DebugCommand = {
        type: 'StepOver',
        observation_id: paused.observationId
      };
      this.ws.send(JSON.stringify(cmd));
    }

    this.sendResponse(response);
  }

  protected stepInRequest(
    response: DebugProtocol.StepInResponse,
    args: DebugProtocol.StepInArguments
  ): void {
    // Step into nested observations
    const paused = Array.from(this.pausedObservations.values())[0];

    if (paused && this.ws && this.ws.readyState === WebSocket.OPEN) {
      const cmd: DebugCommand = {
        type: 'StepInto',
        observation_id: paused.observationId
      };
      this.ws.send(JSON.stringify(cmd));
    }

    this.sendResponse(response);
  }

  protected evaluateRequest(
    response: DebugProtocol.EvaluateResponse,
    args: DebugProtocol.EvaluateArguments
  ): void {
    // Support evaluating expressions like "input.prompt" or "output"
    const paused = Array.from(this.pausedObservations.values())[0];

    if (paused) {
      try {
        let result: any;
        const expr = args.expression.toLowerCase();

        if (expr === 'input') {
          result = paused.context.input;
        } else if (expr === 'output') {
          result = paused.context.output;
        } else if (expr.startsWith('input.')) {
          const key = args.expression.substring(6);
          result = paused.context.input?.[key];
        } else if (expr.startsWith('output.')) {
          const key = args.expression.substring(7);
          result = paused.context.output?.[key];
        } else {
          result = `Unknown expression: ${args.expression}`;
        }

        response.body = {
          result: typeof result === 'object' ? JSON.stringify(result, null, 2) : String(result),
          variablesReference: 0
        };
      } catch (e) {
        response.body = {
          result: `Error: ${e}`,
          variablesReference: 0
        };
      }
    } else {
      response.body = {
        result: 'No paused observation',
        variablesReference: 0
      };
    }

    this.sendResponse(response);
  }

  protected disconnectRequest(
    response: DebugProtocol.DisconnectResponse,
    args: DebugProtocol.DisconnectArguments
  ): void {
    if (this.ws) {
      this.ws.close();
      this.ws = null;
    }
    this.sendResponse(response);
  }

  protected terminateRequest(
    response: DebugProtocol.TerminateResponse,
    args: DebugProtocol.TerminateArguments
  ): void {
    if (this.ws) {
      this.ws.close();
      this.ws = null;
    }
    this.sendResponse(response);
  }
}

// Start the debug adapter
LLMTraceDebugSession.run(LLMTraceDebugSession);

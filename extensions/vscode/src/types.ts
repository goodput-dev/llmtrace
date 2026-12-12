// Trace and Observation types matching the Rust backend

export interface Trace {
  id: string;
  name?: string;
  user_id?: string;
  session_id?: string;
  release?: string;
  version?: string;
  environment?: string;
  tags?: string[];
  public: boolean;
  created_at: string;
  updated_at: string;
  duration?: number;
  total_cost?: number;
  total_tokens?: number;
  has_error?: boolean;
}

export interface Observation {
  id: string;
  trace_id: string;
  parent_observation_id?: string;
  name?: string;
  observation_type: string;
  start_time: string;
  end_time?: string;
  model?: string;
  input?: any;
  output?: any;
  level: string;
  status_message?: string;
  input_usage?: number;
  output_usage?: number;
  total_usage?: number;
  input_cost?: number;
  output_cost?: number;
  total_cost?: number;
  duration?: number;
  latency?: number;
  time_to_first_token?: number;
}

// Tree node for display
export interface TraceTreeNode {
  id: string;
  name: string;
  type: 'trace' | 'observation';
  status: 'running' | 'completed' | 'error' | 'paused';
  children: TraceTreeNode[];
  data: Trace | Observation;
  observationType?: string;
  duration?: number;
  cost?: number;
}

// Live tail WebSocket messages
export interface LiveTailMessage {
  type: 'trace' | 'observation';
  event: 'created' | 'updated' | 'completed';
  data: Trace | Observation;
}

// Debug protocol types
export interface DebugBreakpoint {
  id: string;
  location: BreakpointLocation;
  condition?: string;
  breakOn: 'before' | 'after' | 'both';
  enabled: boolean;
}

export type BreakpointLocation =
  | { type: 'function'; value: string }
  | { type: 'observation_type'; value: string }
  | { type: 'source'; file: string; line: number };

// Debug commands (client -> collector)
export type DebugCommand =
  | { type: 'SetBreakpoint'; breakpoint: DebugBreakpoint }
  | { type: 'RemoveBreakpoint'; id: string }
  | { type: 'Continue'; observation_id?: string }
  | { type: 'StepOver'; observation_id: string }
  | { type: 'StepInto'; observation_id: string }
  | { type: 'ModifyAndRetry'; observation_id: string; new_input: any }
  | { type: 'Inspect'; observation_id: string }
  | { type: 'ListBreakpoints' };

// Simplified breakpoint for debug adapter
export interface DebugBreakpoint {
  id: string;
  location: BreakpointLocation;
  condition?: string;
  breakOn: 'before' | 'after' | 'both';
  enabled: boolean;
}

// Debug events (collector -> client)
export type DebugEvent =
  | {
      type: 'Paused';
      observation_id: string;
      trace_id: string;
      reason: 'breakpoint' | 'step' | 'exception';
      breakpoint_id?: string;
      phase: 'before' | 'after';
      context: PausedContext;
    }
  | { type: 'Resumed'; observation_id: string }
  | { type: 'BreakpointSet'; id: string; resolved: boolean }
  | { type: 'BreakpointList'; breakpoints: DebugBreakpoint[] }
  | { type: 'DebugError'; message: string; observation_id?: string }
  | { type: 'ObservationComplete'; observation_id: string; trace_id: string; output: any; metrics: ObservationMetrics };

export interface PausedContext {
  function_name: string;
  observation_type: string;
  input: any;
  output?: any;
  parent_id?: string;
  depth: number;
  source_location?: SourceLocation;
}

export interface SourceLocation {
  file: string;
  line: number;
  column: number;
}

export interface ObservationMetrics {
  duration_ms: number;
  input_tokens?: number;
  output_tokens?: number;
  cost?: number;
}

// Function metrics for CodeLens display
export interface FunctionMetrics {
  functionName: string;
  callCount: number;
  avgLatency: number;
  totalCost: number;
  errorRate: number;
}

/**
 * Shared types for LLMTrace API
 */

export interface Trace {
  id: string;
  name: string | null;
  timestamp: string | null;
  environment: string | null;
  tags: string[] | null;
  user_id: string | null;
  public: boolean | null;
  metadata: any | null;
}

export interface Observation {
  id: string;
  trace_id: string | null;
  project_id: string;
  environment: string;
  observation_type: string;
  start_time: string;
  end_time: string | null;
  name: string | null;
  metadata: Record<string, any>;
  parent_observation_id: string | null;
  level: string;
  status_message: string | null;
  version: string | null;
  created_at: string;
  updated_at: string;
  model: string | null;
  internal_model_id: string | null;
  model_parameters: any | null;
  input: any | null;
  output: any | null;
  completion_start_time: string | null;
  prompt_id: string | null;
  prompt_name: string | null;
  prompt_version: number | null;
  latency: number | null;
  time_to_first_token: number | null;
  usage_details: Record<string, number>;
  cost_details: Record<string, number>;
  provided_cost_details: Record<string, number>;
  input_cost: number | null;
  output_cost: number | null;
  total_cost: number | null;
  input_usage: number;
  output_usage: number;
  total_usage: number;
}

export interface ObservationTreeNode extends Observation {
  children: ObservationTreeNode[];
  depth: number;
  duration?: number;
}

export interface TraceFilters {
  environment?: string;
  user_id?: string;
  tags?: string[];
  limit?: number;
  offset?: number;
}

export interface BroadcastMessage {
  type: 'connected' | 'TraceCreated' | 'TraceUpdated' | 'ObservationCreated' | 'ObservationUpdated' | 'ScoreCreated';
  message?: string;
  trace_id?: string;
  observation_id?: string;
  score_id?: string;
}

export interface TraceComparison {
  traces: Trace[];
  observations: Record<string, Observation[]>;
}

export interface ClientConfig {
  baseUrl: string;
  apiKey?: string;
  timeout?: number;
}

export class APIError extends Error {
  constructor(
    message: string,
    public status?: number,
    public response?: any
  ) {
    super(message);
    this.name = 'APIError';
  }
}

// Aligned with Rust src/models.rs Trace struct
export interface Trace {
  id: string
  tenant_id: string
  name?: string
  timestamp?: string
  environment?: string
  tags?: string[]
  bookmarked?: boolean
  public?: boolean
  release?: string
  version?: string
  input?: any
  output?: any
  metadata?: Record<string, any>
  created_at?: string
  updated_at?: string
  session_id?: string
  user_id?: string
  project_id?: string
  deleted_at?: string
  deleted_by?: string
  // Aggregates some endpoints attach to a trace
  duration?: number
  total_cost?: number
  total_tokens?: number
  deletion_reason?: 'gdpr' | 'retention_policy' | 'user_request' | 'data_quality' | 'compliance' | 'other'
}

// Aligned with Rust src/models.rs Observation struct
export interface Observation {
  id: string
  tenant_id: string
  trace_id?: string
  project_id: string
  environment: string
  observation_type: 'generation' | 'span' | 'event' | 'tool'
  start_time: string
  end_time?: string
  name?: string
  metadata: Record<string, any>
  parent_observation_id?: string
  replay_source_id?: string
  level: 'debug' | 'default' | 'warning' | 'error'
  status_message?: string
  version?: string
  created_at: string
  updated_at: string
  model?: string
  model_id?: string
  model_parameters?: Record<string, any>
  input?: any
  output?: any
  usage_details?: UsageDetails
  cost_details?: CostDetails
  latency?: number
  time_to_first_token?: number
  completion_start_time?: string
  prompt_tokens?: number
  completion_tokens?: number
  total_tokens?: number
  unit?: string
  total_cost?: number
  input_cost?: number
  output_cost?: number
  prompt_name?: string
  prompt_version?: number
  deleted_at?: string
  deleted_by?: string
  deletion_reason?: 'gdpr' | 'retention_policy' | 'user_request' | 'data_quality' | 'compliance' | 'other'
}

export interface UsageDetails {
  prompt_tokens?: number
  completion_tokens?: number
  total_tokens?: number
}

export interface CostDetails {
  input_cost?: number
  output_cost?: number
  total_cost?: number
  currency?: string
}

export interface Score {
  id: string
  tenant_id: string
  trace_id?: string
  observation_id?: string
  project_id: string
  name: string
  value: number
  source: 'api' | 'user' | 'review' | 'eval'
  comment?: string
  data_type: 'numeric' | 'categorical' | 'boolean'
  config_id?: string
  created_at: string
  updated_at: string
  deleted_at?: string
  deleted_by?: string
  deletion_reason?: 'gdpr' | 'retention_policy' | 'user_request' | 'data_quality' | 'compliance' | 'other'
}

export interface Session {
  id: string
  tenant_id: string
  project_id: string
  created_at: string
  bookmarked?: boolean
  public?: boolean
  deleted_at?: string
  deleted_by?: string
  deletion_reason?: 'gdpr' | 'retention_policy' | 'user_request' | 'data_quality' | 'compliance' | 'other'
}

export interface TraceFilter {
  error?: boolean
  min_cost?: number
  max_cost?: number
  tags?: string[]
  environment?: string
  user_id?: string
  session_id?: string
  start_time?: string
  end_time?: string
  limit?: number
}

export interface ObservationFilter {
  trace_id?: string
  error?: boolean
  min_cost?: number
  max_cost?: number
  min_latency?: number
  max_latency?: number
  model?: string
  observation_type?: string
  environment?: string
  start_time?: string
  end_time?: string
  limit?: number
}

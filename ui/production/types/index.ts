// Types for LLMTrace Production UI

export interface Trace {
  id: string
  tenant_id?: string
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
  deleted_at?: string | null
}

export interface Observation {
  id: string
  tenant_id?: string
  trace_id?: string
  project_id: string
  environment: string
  observation_type: ObservationType
  start_time: string
  end_time?: string
  name?: string
  metadata: Record<string, any>
  parent_observation_id?: string
  level: ObservationLevel
  status_message?: string
  version?: string
  created_at: string
  updated_at: string
  model?: string
  model_parameters?: any
  input?: any
  output?: any
  latency?: number
  time_to_first_token?: number
  usage_details: Record<string, number>
  cost_details: Record<string, number>
  input_cost?: number
  output_cost?: number
  total_cost?: number
  input_usage: number
  output_usage: number
  total_usage: number
}

export type ObservationType = 'SPAN' | 'GENERATION' | 'EVENT'
export type ObservationLevel = 'DEBUG' | 'DEFAULT' | 'WARNING' | 'ERROR'

export interface Project {
  id: string
  name: string
  description?: string
  created_at: string
  updated_at: string
  tenant_id: string
}

export interface ApiKey {
  id: string
  name: string
  key_prefix: string
  created_at: string
  last_used_at?: string
  expires_at?: string
  scopes: string[]
  project_id?: string
}

export interface DashboardMetrics {
  total_traces: number
  total_observations: number
  avg_latency_ms: number
  total_cost_usd: number
  error_rate: number
  traces_today: number
  cost_today_usd: number
}

export interface TraceFilters {
  environment?: string
  user_id?: string
  session_id?: string
  tags?: string[]
  start_time?: string
  end_time?: string
  has_error?: string
  min_cost?: number
  max_cost?: number
  limit?: number
  offset?: number
}

export interface PaginatedResponse<T> {
  data: T[]
  total: number
  limit: number
  offset: number
  has_more: boolean
}

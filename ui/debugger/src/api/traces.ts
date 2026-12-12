import type { Trace, Observation, TraceFilter, ObservationFilter } from '@/types/trace'

const API_BASE_URL = '/api'

/**
 * Fetch all traces with optional filtering
 */
export async function fetchTraces(filter?: TraceFilter): Promise<Trace[]> {
  const params = new URLSearchParams()
  if (filter?.error !== undefined) params.append('error', String(filter.error))
  if (filter?.min_cost !== undefined) params.append('min_cost', String(filter.min_cost))
  if (filter?.max_cost !== undefined) params.append('max_cost', String(filter.max_cost))
  if (filter?.tags) params.append('tags', filter.tags.join(','))
  if (filter?.environment) params.append('environment', filter.environment)
  if (filter?.user_id) params.append('user_id', filter.user_id)
  if (filter?.session_id) params.append('session_id', filter.session_id)
  if (filter?.start_time) params.append('start_time', filter.start_time)
  if (filter?.end_time) params.append('end_time', filter.end_time)
  if (filter?.limit !== undefined) params.append('limit', String(filter.limit))

  const url = `${API_BASE_URL}/traces${params.toString() ? `?${params.toString()}` : ''}`
  const response = await fetch(url)

  if (!response.ok) {
    throw new Error(`Failed to fetch traces: ${response.statusText}`)
  }

  return response.json()
}

/**
 * Search traces with advanced filtering
 */
export async function searchTraces(filter: TraceFilter): Promise<Trace[]> {
  const params = new URLSearchParams()
  if (filter.error !== undefined) params.append('error', String(filter.error))
  if (filter.min_cost !== undefined) params.append('min_cost', String(filter.min_cost))
  if (filter.max_cost !== undefined) params.append('max_cost', String(filter.max_cost))
  if (filter.tags) params.append('tags', filter.tags.join(','))
  if (filter.environment) params.append('environment', filter.environment)
  if (filter.user_id) params.append('user_id', filter.user_id)
  if (filter.session_id) params.append('session_id', filter.session_id)
  if (filter.start_time) params.append('start_time', filter.start_time)
  if (filter.end_time) params.append('end_time', filter.end_time)
  if (filter.limit !== undefined) params.append('limit', String(filter.limit))

  const response = await fetch(`${API_BASE_URL}/traces/search?${params.toString()}`)

  if (!response.ok) {
    throw new Error(`Failed to search traces: ${response.statusText}`)
  }

  return response.json()
}

/**
 * Fetch a single trace by ID
 */
export async function fetchTraceById(id: string): Promise<Trace> {
  const response = await fetch(`${API_BASE_URL}/traces/${id}`)

  if (!response.ok) {
    throw new Error(`Failed to fetch trace: ${response.statusText}`)
  }

  return response.json()
}

/**
 * Fetch observations for a specific trace
 */
export async function fetchObservationsByTraceId(traceId: string): Promise<Observation[]> {
  const response = await fetch(`${API_BASE_URL}/traces/${traceId}/observations`)

  if (!response.ok) {
    throw new Error(`Failed to fetch observations: ${response.statusText}`)
  }

  return response.json()
}

/**
 * Fetch a single observation by ID
 */
export async function fetchObservationById(id: string): Promise<Observation> {
  const response = await fetch(`${API_BASE_URL}/observations/${id}`)

  if (!response.ok) {
    throw new Error(`Failed to fetch observation: ${response.statusText}`)
  }

  return response.json()
}

/**
 * Search observations with advanced filtering
 */
export async function searchObservations(filter: ObservationFilter): Promise<Observation[]> {
  const params = new URLSearchParams()
  if (filter.trace_id) params.append('trace_id', filter.trace_id)
  if (filter.error !== undefined) params.append('error', String(filter.error))
  if (filter.min_cost !== undefined) params.append('min_cost', String(filter.min_cost))
  if (filter.max_cost !== undefined) params.append('max_cost', String(filter.max_cost))
  if (filter.min_latency !== undefined) params.append('min_latency', String(filter.min_latency))
  if (filter.max_latency !== undefined) params.append('max_latency', String(filter.max_latency))
  if (filter.model) params.append('model', filter.model)
  if (filter.observation_type) params.append('observation_type', filter.observation_type)
  if (filter.environment) params.append('environment', filter.environment)
  if (filter.start_time) params.append('start_time', filter.start_time)
  if (filter.end_time) params.append('end_time', filter.end_time)
  if (filter.limit !== undefined) params.append('limit', String(filter.limit))

  const response = await fetch(`${API_BASE_URL}/observations/search?${params.toString()}`)

  if (!response.ok) {
    throw new Error(`Failed to search observations: ${response.statusText}`)
  }

  return response.json()
}

/**
 * Compare multiple traces
 */
export async function compareTraces(traceIds: string[]): Promise<any> {
  const params = new URLSearchParams()
  traceIds.forEach(id => params.append('trace_ids', id))

  const response = await fetch(`${API_BASE_URL}/traces/compare?${params.toString()}`)

  if (!response.ok) {
    throw new Error(`Failed to compare traces: ${response.statusText}`)
  }

  return response.json()
}

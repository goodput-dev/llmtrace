// Traces composable for LLMTrace Production UI

import type { Trace, Observation, TraceFilters, DashboardMetrics } from '~/types'

export function useTraces() {
  const api = useApi()

  const traces = ref<Trace[]>([])
  const currentTrace = ref<Trace | null>(null)
  const observations = ref<Observation[]>([])
  const loading = ref(false)
  const error = ref<string | null>(null)

  async function fetchTraces(filters?: TraceFilters): Promise<Trace[]> {
    loading.value = true
    error.value = null
    try {
      const result = await api.get<Trace[]>('/api/traces', filters)
      traces.value = result
      return result
    } catch (e: any) {
      error.value = e.message
      return []
    } finally {
      loading.value = false
    }
  }

  async function fetchTrace(traceId: string): Promise<Trace | null> {
    loading.value = true
    error.value = null
    try {
      const result = await api.get<Trace>(`/api/traces/${traceId}`)
      currentTrace.value = result
      return result
    } catch (e: any) {
      error.value = e.message
      return null
    } finally {
      loading.value = false
    }
  }

  async function fetchObservations(traceId: string): Promise<Observation[]> {
    loading.value = true
    error.value = null
    try {
      const result = await api.get<Observation[]>(`/api/traces/${traceId}/observations`)
      observations.value = result
      return result
    } catch (e: any) {
      error.value = e.message
      return []
    } finally {
      loading.value = false
    }
  }

  async function deleteTrace(traceId: string, deletedBy: string): Promise<boolean> {
    loading.value = true
    error.value = null
    try {
      await api.post(`/api/traces/${traceId}/soft-delete`, {
        deleted_by: deletedBy,
        reason: 'UserRequested',
      })
      // Remove from local state
      traces.value = traces.value.filter((t) => t.id !== traceId)
      return true
    } catch (e: any) {
      error.value = e.message
      return false
    } finally {
      loading.value = false
    }
  }

  async function restoreTrace(traceId: string): Promise<boolean> {
    loading.value = true
    error.value = null
    try {
      await api.post(`/api/traces/${traceId}/restore`)
      return true
    } catch (e: any) {
      error.value = e.message
      return false
    } finally {
      loading.value = false
    }
  }

  return {
    traces,
    currentTrace,
    observations,
    loading,
    error,
    fetchTraces,
    fetchTrace,
    fetchObservations,
    deleteTrace,
    restoreTrace,
  }
}

export function useDashboardMetrics() {
  const api = useApi()

  const metrics = ref<DashboardMetrics>({
    total_traces: 0,
    total_observations: 0,
    avg_latency_ms: 0,
    total_cost_usd: 0,
    error_rate: 0,
    traces_today: 0,
    cost_today_usd: 0,
  })
  const loading = ref(false)
  const error = ref<string | null>(null)

  async function fetchMetrics(): Promise<DashboardMetrics> {
    loading.value = true
    error.value = null
    try {
      // Fetch traces to compute metrics
      const traces = await api.get<any[]>('/api/traces', { limit: 1000 })

      // Compute metrics from traces
      const today = new Date()
      today.setHours(0, 0, 0, 0)

      let totalLatency = 0
      let latencyCount = 0
      let totalCost = 0
      let errorCount = 0
      let tracesToday = 0
      let costToday = 0

      for (const trace of traces) {
        // Count traces today
        if (trace.timestamp) {
          const traceDate = new Date(trace.timestamp)
          if (traceDate >= today) {
            tracesToday++
          }
        }
      }

      // Fetch observations for more detailed metrics
      const observations = await api.get<any[]>('/api/observations/deleted', {
        limit: 0, // Just checking endpoint
      }).catch(() => [])

      // For now, use trace count as primary metric
      metrics.value = {
        total_traces: traces.length,
        total_observations: 0, // Would need separate endpoint
        avg_latency_ms: latencyCount > 0 ? totalLatency / latencyCount : 0,
        total_cost_usd: totalCost,
        error_rate: traces.length > 0 ? (errorCount / traces.length) * 100 : 0,
        traces_today: tracesToday,
        cost_today_usd: costToday,
      }

      return metrics.value
    } catch (e: any) {
      error.value = e.message
      return metrics.value
    } finally {
      loading.value = false
    }
  }

  return {
    metrics,
    loading,
    error,
    fetchMetrics,
  }
}

import { defineStore } from 'pinia'
import { ref } from 'vue'
import type { Trace, TraceFilter } from '@/types/trace'
import { fetchTraces as apiFetchTraces, fetchTraceById as apiFetchTraceById } from '@/api/traces'

export const useTracesStore = defineStore('traces', () => {
  const traces = ref<Trace[]>([])
  const loading = ref(false)
  const error = ref<string | null>(null)

  async function fetchTraces(filter?: TraceFilter) {
    loading.value = true
    error.value = null
    try {
      traces.value = await apiFetchTraces(filter)
    } catch (e) {
      error.value = e instanceof Error ? e.message : 'An error occurred'
      console.error('Error fetching traces:', e)
    } finally {
      loading.value = false
    }
  }

  async function fetchTraceById(id: string) {
    loading.value = true
    error.value = null
    try {
      return await apiFetchTraceById(id)
    } catch (e) {
      error.value = e instanceof Error ? e.message : 'An error occurred'
      console.error('Error fetching trace:', e)
      return null
    } finally {
      loading.value = false
    }
  }

  function addOrUpdateTrace(trace: Trace) {
    const existingIndex = traces.value.findIndex(t => t.id === trace.id)
    if (existingIndex >= 0) {
      // Update existing trace
      traces.value[existingIndex] = trace
    } else {
      // Add new trace at the beginning (most recent first)
      traces.value.unshift(trace)
    }
  }

  function removeTrace(id: string) {
    traces.value = traces.value.filter(t => t.id !== id)
  }

  return {
    traces,
    loading,
    error,
    fetchTraces,
    fetchTraceById,
    addOrUpdateTrace,
    removeTrace,
  }
})

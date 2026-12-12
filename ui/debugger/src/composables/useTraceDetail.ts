import { ref } from 'vue'
import type { Trace } from './useTraces'

export interface Observation {
  id: string
  trace_id: string | null
  project_id: string
  environment: string
  observation_type: string
  start_time: string
  end_time: string | null
  name: string | null
  metadata: Record<string, any>
  parent_observation_id: string | null
  level: string
  status_message: string | null
  version: string | null
  created_at: string
  updated_at: string
  model: string | null
  internal_model_id: string | null
  model_parameters: any | null
  input: any | null
  output: any | null
  completion_start_time: string | null
  prompt_id: string | null
  prompt_name: string | null
  prompt_version: number | null
  latency: number | null
  time_to_first_token: number | null
  usage_details: Record<string, number>
  cost_details: Record<string, number>
  provided_cost_details: Record<string, number>
  input_cost: number | null
  output_cost: number | null
  total_cost: number | null
  input_usage: number
  output_usage: number
  total_usage: number
}

export interface ObservationTreeNode extends Observation {
  children: ObservationTreeNode[]
  depth: number
  duration?: number
}

export function useTraceDetail(traceId: string) {
  const trace = ref<Trace | null>(null)
  const observations = ref<Observation[]>([])
  const observationTree = ref<ObservationTreeNode[]>([])
  const loading = ref(false)
  const error = ref<string | null>(null)

  async function fetchTraceDetail() {
    if (!traceId) {
      error.value = 'No trace ID provided'
      return
    }

    loading.value = true
    error.value = null

    try {
      // Fetch trace details
      const traceResponse = await fetch(`/api/traces/${traceId}`)
      if (!traceResponse.ok) {
        throw new Error(`HTTP error! status: ${traceResponse.status}`)
      }
      trace.value = await traceResponse.json()

      // Fetch observations
      const obsResponse = await fetch(`/api/traces/${traceId}/observations`)
      if (!obsResponse.ok) {
        throw new Error(`HTTP error! status: ${obsResponse.status}`)
      }
      observations.value = await obsResponse.json()

      // Build observation tree
      observationTree.value = buildObservationTree(observations.value)
    } catch (e) {
      error.value = e instanceof Error ? e.message : 'Failed to fetch trace detail'
      console.error('Failed to fetch trace detail:', e)
    } finally {
      loading.value = false
    }
  }

  function buildObservationTree(obs: Observation[]): ObservationTreeNode[] {
    // Create a map of observations by ID
    const obsMap = new Map<string, ObservationTreeNode>()

    // Initialize all nodes
    obs.forEach(o => {
      const duration = calculateDuration(o.start_time, o.end_time)
      obsMap.set(o.id, {
        ...o,
        children: [],
        depth: 0,
        duration
      })
    })

    // Build the tree structure
    const roots: ObservationTreeNode[] = []

    obsMap.forEach(node => {
      if (node.parent_observation_id) {
        const parent = obsMap.get(node.parent_observation_id)
        if (parent) {
          node.depth = parent.depth + 1
          parent.children.push(node)
        } else {
          // Parent not found, treat as root
          roots.push(node)
        }
      } else {
        // No parent, it's a root node
        roots.push(node)
      }
    })

    // Sort children by start_time
    function sortChildren(nodes: ObservationTreeNode[]) {
      nodes.sort((a, b) => {
        const aTime = new Date(a.start_time).getTime()
        const bTime = new Date(b.start_time).getTime()
        return aTime - bTime
      })
      nodes.forEach(node => sortChildren(node.children))
    }

    sortChildren(roots)

    return roots
  }

  function calculateDuration(startTime: string, endTime: string | null): number | undefined {
    if (!endTime) return undefined

    try {
      const start = new Date(startTime).getTime()
      const end = new Date(endTime).getTime()
      return end - start
    } catch (e) {
      return undefined
    }
  }

  function formatDuration(ms: number | undefined): string {
    if (ms === undefined) return 'Running...'
    if (ms < 1) return '<1ms'
    if (ms < 1000) return `${Math.round(ms)}ms`
    return `${(ms / 1000).toFixed(2)}s`
  }

  function formatCost(cost: number | null | undefined): string {
    if (cost === null || cost === undefined) return '-'
    return `$${cost.toFixed(6)}`
  }

  function getObservationTypeColor(type: string): string {
    const colors: Record<string, string> = {
      'SPAN': 'bg-blue-500',
      'GENERATION': 'bg-green-500',
      'EVENT': 'bg-purple-500',
      'AGENT': 'bg-orange-500',
      'TOOL': 'bg-yellow-500',
      'CHAIN': 'bg-pink-500',
      'RETRIEVER': 'bg-cyan-500',
      'EVALUATOR': 'bg-red-500',
      'EMBEDDING': 'bg-indigo-500',
      'GUARDRAIL': 'bg-gray-500',
    }
    return colors[type] || 'bg-gray-400'
  }

  function getLevelColor(level: string): string {
    const colors: Record<string, string> = {
      'DEBUG': 'text-gray-400',
      'DEFAULT': 'text-blue-400',
      'WARNING': 'text-yellow-400',
      'ERROR': 'text-red-400',
    }
    return colors[level] || 'text-gray-400'
  }

  return {
    trace,
    observations,
    observationTree,
    loading,
    error,
    fetchTraceDetail,
    formatDuration,
    formatCost,
    getObservationTypeColor,
    getLevelColor,
  }
}

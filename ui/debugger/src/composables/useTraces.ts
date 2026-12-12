import { ref, onMounted, onUnmounted } from 'vue'

export interface Trace {
  id: string
  name: string | null
  timestamp: string | null
  environment: string | null
  tags: string[] | null
  user_id: string | null
  public: boolean | null
  metadata: any | null
  _isNew?: boolean  // Internal flag for highlighting new traces
}

export interface BroadcastMessage {
  type: 'connected' | 'TraceCreated' | 'TraceUpdated' | 'ObservationCreated' | 'ObservationUpdated' | 'ScoreCreated'
  message?: string
  trace_id?: string
  observation_id?: string
  score_id?: string
}

export function useTraces() {
  const traces = ref<Trace[]>([])
  const loading = ref(false)
  const error = ref<string | null>(null)
  const connected = ref(false)

  let ws: WebSocket | null = null
  let reconnectTimeout: ReturnType<typeof setTimeout> | null = null

  // Fetch traces from API
  async function fetchTraces() {
    loading.value = true
    error.value = null

    try {
      const response = await fetch('/api/traces')
      if (!response.ok) {
        throw new Error(`HTTP error! status: ${response.status}`)
      }
      traces.value = await response.json()
    } catch (e) {
      error.value = e instanceof Error ? e.message : 'Failed to fetch traces'
      console.error('Failed to fetch traces:', e)
    } finally {
      loading.value = false
    }
  }

  // Fetch a single trace by ID
  async function fetchTrace(id: string): Promise<Trace | null> {
    try {
      const response = await fetch(`/api/traces/${id}`)
      if (!response.ok) {
        if (response.status === 404) {
          return null
        }
        throw new Error(`HTTP error! status: ${response.status}`)
      }
      return await response.json()
    } catch (e) {
      console.error(`Failed to fetch trace ${id}:`, e)
      return null
    }
  }

  // Connect to WebSocket for real-time updates
  function connectWebSocket() {
    const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:'
    const wsUrl = `${protocol}//${window.location.host}/ws`

    console.log('Connecting to WebSocket:', wsUrl)
    ws = new WebSocket(wsUrl)

    ws.onopen = () => {
      console.log('WebSocket connected')
      connected.value = true
      // Clear any reconnect timeout
      if (reconnectTimeout) {
        clearTimeout(reconnectTimeout)
        reconnectTimeout = null
      }
    }

    ws.onmessage = async (event) => {
      try {
        const message: BroadcastMessage = JSON.parse(event.data)
        console.log('WebSocket message:', message)

        switch (message.type) {
          case 'connected':
            console.log('WebSocket acknowledged:', message.message)
            break

          case 'TraceCreated':
            if (message.trace_id) {
              // Fetch the new trace and add it to the list
              const newTrace = await fetchTrace(message.trace_id)
              if (newTrace) {
                newTrace._isNew = true
                traces.value.unshift(newTrace)

                // Remove the highlight after 3 seconds
                setTimeout(() => {
                  const trace = traces.value.find(t => t.id === newTrace.id)
                  if (trace) {
                    trace._isNew = false
                  }
                }, 3000)
              }
            }
            break

          case 'TraceUpdated':
            if (message.trace_id) {
              // Fetch updated trace and replace it in the list
              const updatedTrace = await fetchTrace(message.trace_id)
              if (updatedTrace) {
                const index = traces.value.findIndex(t => t.id === message.trace_id)
                if (index !== -1) {
                  traces.value[index] = updatedTrace
                }
              }
            }
            break

          case 'ObservationCreated':
          case 'ObservationUpdated':
          case 'ScoreCreated':
            // Could trigger a refresh or show a notification
            console.log(`${message.type}:`, message)
            break
        }
      } catch (e) {
        console.error('Failed to parse WebSocket message:', e)
      }
    }

    ws.onerror = (event) => {
      console.error('WebSocket error:', event)
      connected.value = false
    }

    ws.onclose = () => {
      console.log('WebSocket closed, attempting reconnect in 5s...')
      connected.value = false
      ws = null

      // Attempt to reconnect after 5 seconds
      reconnectTimeout = setTimeout(() => {
        connectWebSocket()
      }, 5000)
    }
  }

  // Disconnect WebSocket
  function disconnectWebSocket() {
    if (ws) {
      ws.close()
      ws = null
    }
    if (reconnectTimeout) {
      clearTimeout(reconnectTimeout)
      reconnectTimeout = null
    }
    connected.value = false
  }

  // Setup: fetch initial data and connect WebSocket
  onMounted(() => {
    fetchTraces()
    connectWebSocket()
  })

  // Cleanup: disconnect WebSocket
  onUnmounted(() => {
    disconnectWebSocket()
  })

  return {
    traces,
    loading,
    error,
    connected,
    fetchTraces,
    fetchTrace,
  }
}

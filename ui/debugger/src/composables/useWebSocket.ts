import { ref, onUnmounted, onMounted } from 'vue'
import type { Trace, Observation } from '@/types/trace'

export interface WebSocketMessage {
  type: 'trace_created' | 'trace_updated' | 'observation_created' | 'observation_updated'
  data: Trace | Observation
}

export function useWebSocket(url: string = '/ws') {
  const socket = ref<WebSocket | null>(null)
  const connected = ref(false)
  const error = ref<string | null>(null)
  const reconnectAttempts = ref(0)
  const maxReconnectAttempts = 10
  const reconnectDelay = 1000 // Start with 1 second

  const callbacks: {
    onMessage?: (message: WebSocketMessage) => void
    onConnect?: () => void
    onDisconnect?: () => void
    onError?: (err: Event) => void
  } = {}

  function connect() {
    try {
      // Determine WebSocket URL based on current location
      const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:'
      const host = window.location.host
      const wsUrl = `${protocol}//${host}${url}`

      socket.value = new WebSocket(wsUrl)

      socket.value.onopen = () => {
        connected.value = true
        error.value = null
        reconnectAttempts.value = 0
        console.log('WebSocket connected')
        callbacks.onConnect?.()
      }

      socket.value.onmessage = (event) => {
        try {
          const message: WebSocketMessage = JSON.parse(event.data)
          callbacks.onMessage?.(message)
        } catch (err) {
          console.error('Failed to parse WebSocket message:', err)
        }
      }

      socket.value.onerror = (event) => {
        error.value = 'WebSocket error occurred'
        console.error('WebSocket error:', event)
        callbacks.onError?.(event)
      }

      socket.value.onclose = () => {
        connected.value = false
        console.log('WebSocket disconnected')
        callbacks.onDisconnect?.()

        // Attempt to reconnect with exponential backoff
        if (reconnectAttempts.value < maxReconnectAttempts) {
          const delay = reconnectDelay * Math.pow(2, reconnectAttempts.value)
          console.log(`Attempting to reconnect in ${delay}ms (attempt ${reconnectAttempts.value + 1}/${maxReconnectAttempts})`)
          setTimeout(() => {
            reconnectAttempts.value++
            connect()
          }, delay)
        } else {
          error.value = 'Failed to connect after multiple attempts'
        }
      }
    } catch (err) {
      error.value = err instanceof Error ? err.message : 'Failed to create WebSocket'
      console.error('WebSocket creation error:', err)
    }
  }

  function disconnect() {
    if (socket.value) {
      socket.value.close()
      socket.value = null
      connected.value = false
    }
  }

  function send(message: any) {
    if (socket.value && connected.value) {
      socket.value.send(JSON.stringify(message))
    } else {
      console.error('Cannot send message: WebSocket not connected')
    }
  }

  function onMessage(callback: (message: WebSocketMessage) => void) {
    callbacks.onMessage = callback
  }

  function onConnect(callback: () => void) {
    callbacks.onConnect = callback
  }

  function onDisconnect(callback: () => void) {
    callbacks.onDisconnect = callback
  }

  function onError(callback: (err: Event) => void) {
    callbacks.onError = callback
  }

  onMounted(() => {
    connect()
  })

  onUnmounted(() => {
    disconnect()
  })

  return {
    connected,
    error,
    send,
    onMessage,
    onConnect,
    onDisconnect,
    onError,
    reconnect: connect,
    disconnect,
  }
}

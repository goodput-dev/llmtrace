<template>
  <div class="live-tail">
    <!-- Timeline Histogram -->
    <TimelineHistogram
      :environment="filters.environment"
      @bucketClick="onHistogramClick"
    />

    <!-- Header with controls -->
    <div class="live-tail-header">
      <div class="header-left">
        <h1 class="title">Live Tail</h1>
        <span class="status-indicator" :class="{ connected, connecting, error: connectionError }">
          <span class="status-dot"></span>
          {{ connectionStatus }}
        </span>
      </div>

      <div class="header-right">
        <!-- Filters -->
        <div class="filters">
          <input
            v-model="filters.minCost"
            type="number"
            step="0.01"
            placeholder="Min cost ($)"
            class="filter-input"
            @input="applyFilters"
          />
          <input
            v-model="filters.minLatency"
            type="number"
            step="10"
            placeholder="Min latency (ms)"
            class="filter-input"
            @input="applyFilters"
          />
          <label class="filter-checkbox">
            <input
              v-model="filters.errorsOnly"
              type="checkbox"
              @change="applyFilters"
            />
            Errors only
          </label>
        </div>

        <!-- Controls -->
        <div class="controls">
          <button
            @click="togglePause"
            :class="['btn', paused ? 'btn-primary' : 'btn-secondary']"
            :title="paused ? 'Resume' : 'Pause'"
          >
            {{ paused ? '▶' : '⏸' }}
          </button>
          <button
            @click="clearEvents"
            class="btn btn-secondary"
            title="Clear"
          >
            🗑
          </button>
          <button
            @click="toggleAutoScroll"
            :class="['btn', autoScroll ? 'btn-primary' : 'btn-secondary']"
            title="Auto-scroll"
          >
            {{ autoScroll ? '↓' : '↕' }}
          </button>
        </div>
      </div>
    </div>

    <!-- Event stream -->
    <div class="event-stream" ref="eventStreamRef" @scroll="onScroll">
      <div
        v-for="event in events"
        :key="event.id"
        :class="['event-item', `event-${event.type}`, { 'event-new': event.isNew, 'event-error': event.hasError }]"
        @click="selectEvent(event)"
      >
        <div class="event-time">{{ formatTimestamp(event.timestamp) }}</div>
        <div class="event-type-badge">{{ event.type }}</div>
        <div class="event-content">
          <div class="event-name">{{ event.name || event.id.substring(0, 8) }}</div>
          <div class="event-meta">
            <span v-if="event.traceId" class="meta-item">trace: {{ event.traceId.substring(0, 8) }}</span>
            <span v-if="event.cost" class="meta-item cost">${{ event.cost.toFixed(4) }}</span>
            <span v-if="event.latency" class="meta-item latency">{{ event.latency }}ms</span>
            <span v-if="event.hasError" class="meta-item error">ERROR</span>
          </div>
        </div>
        <div class="event-actions">
          <button @click.stop="viewDetails(event)" class="btn-icon" title="View details">
            →
          </button>
        </div>
      </div>

      <div v-if="events.length === 0" class="empty-state">
        <p>Waiting for events...</p>
        <p class="hint">Events will appear here in real-time</p>
      </div>
    </div>

    <!-- Stats footer -->
    <div class="live-tail-footer">
      <div class="stats">
        <span class="stat-item">Total: {{ events.length }}</span>
        <span class="stat-item">Rate: {{ eventsPerSecond.toFixed(1) }} /s</span>
        <span v-if="droppedEvents > 0" class="stat-item warning">Dropped: {{ droppedEvents }}</span>
      </div>
      <div class="footer-hint">
        Press Space to pause/resume • ↓ to toggle auto-scroll • C to clear
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, nextTick } from 'vue'
import { useRouter } from 'vue-router'
import TimelineHistogram from '@/components/TimelineHistogram.vue'

const router = useRouter()

// State
const events = ref<any[]>([])
const connected = ref(false)
const connecting = ref(false)
const connectionError = ref(false)
const paused = ref(false)
const autoScroll = ref(true)
const droppedEvents = ref(0)
const eventsPerSecond = ref(0)

// Filters
const filters = ref({
  minCost: null as number | null,
  minLatency: null as number | null,
  errorsOnly: false,
  environment: undefined as string | undefined
})

// Refs
const eventStreamRef = ref<HTMLElement | null>(null)
let eventSource: EventSource | null = null
let reconnectTimeout: number | null = null
let rateCalculationInterval: number | null = null
let eventsLastSecond = 0

// Computed
const connectionStatus = computed(() => {
  if (connectionError.value) return 'ERROR'
  if (connected.value) return 'LIVE'
  if (connecting.value) return 'CONNECTING...'
  return 'DISCONNECTED'
})

// Methods
function connectSSE() {
  if (eventSource) {
    eventSource.close()
  }

  connecting.value = true
  connectionError.value = false

  // Build query string from filters
  const params = new URLSearchParams()
  if (filters.value.minCost) params.append('min_cost', filters.value.minCost.toString())
  if (filters.value.minLatency) params.append('min_latency', filters.value.minLatency.toString())
  if (filters.value.errorsOnly) params.append('errors_only', 'true')

  const url = `/api/traces/stream${params.toString() ? '?' + params.toString() : ''}`

  eventSource = new EventSource(url)

  eventSource.onopen = () => {
    connected.value = true
    connecting.value = false
    connectionError.value = false
    console.log('SSE connected')
  }

  eventSource.onmessage = (e) => {
    if (paused.value) return

    try {
      const data = JSON.parse(e.data)

      // Handle lag warnings
      if (data.type === 'lag_warning') {
        droppedEvents.value += data.skipped
        return
      }

      // Add event to list
      const event = {
        ...data,
        id: data.trace?.id || data.observation?.id || Math.random().toString(),
        type: data.type === 'trace' ? 'TRACE' : 'OBSERVATION',
        name: data.trace?.name || data.observation?.name,
        traceId: data.observation?.trace_id || data.trace?.id,
        timestamp: new Date().toISOString(),
        isNew: true,
        cost: extractCost(data),
        latency: extractLatency(data),
        hasError: extractError(data)
      }

      events.value.push(event)
      eventsLastSecond++

      // Limit event buffer size
      if (events.value.length > 1000) {
        events.value.shift()
      }

      // Remove new badge after animation
      setTimeout(() => {
        event.isNew = false
      }, 2000)

      // Auto-scroll if enabled
      if (autoScroll.value) {
        nextTick(() => {
          scrollToBottom()
        })
      }
    } catch (err) {
      console.error('Error parsing SSE message:', err)
    }
  }

  eventSource.onerror = () => {
    connected.value = false
    connecting.value = false
    connectionError.value = true
    console.error('SSE connection error')

    // Attempt reconnection after 3 seconds
    reconnectTimeout = window.setTimeout(() => {
      console.log('Attempting to reconnect...')
      connectSSE()
    }, 3000)
  }
}

function extractCost(data: any): number | null {
  const obs = data.observation
  if (!obs?.metadata) return null

  const costKey = Object.keys(obs.metadata).find(k => k.includes('cost'))
  if (costKey && obs.metadata[costKey]) {
    const value = obs.metadata[costKey]
    return typeof value === 'number' ? value : null
  }
  return null
}

function extractLatency(data: any): number | null {
  const obs = data.observation
  if (!obs?.metadata) return null

  const latencyKey = Object.keys(obs.metadata).find(k => k.includes('latency'))
  if (latencyKey && obs.metadata[latencyKey]) {
    const value = obs.metadata[latencyKey]
    return typeof value === 'number' ? value : null
  }
  return null
}

function extractError(data: any): boolean {
  const obs = data.observation
  if (!obs?.metadata) return false

  const errorKey = Object.keys(obs.metadata).find(k => k.includes('error'))
  if (errorKey) {
    const value = obs.metadata[errorKey]
    return value === true || value === 'true'
  }
  return false
}

function togglePause() {
  paused.value = !paused.value
}

function clearEvents() {
  events.value = []
  droppedEvents.value = 0
}

function toggleAutoScroll() {
  autoScroll.value = !autoScroll.value
  if (autoScroll.value) {
    scrollToBottom()
  }
}

function scrollToBottom() {
  if (eventStreamRef.value) {
    eventStreamRef.value.scrollTop = eventStreamRef.value.scrollHeight
  }
}

function onScroll() {
  if (!eventStreamRef.value) return

  // Disable auto-scroll if user scrolls up
  const { scrollTop, scrollHeight, clientHeight } = eventStreamRef.value
  const isAtBottom = scrollHeight - scrollTop - clientHeight < 50

  if (!isAtBottom && autoScroll.value) {
    autoScroll.value = false
  } else if (isAtBottom && !autoScroll.value) {
    autoScroll.value = true
  }
}

function applyFilters() {
  // Reconnect with new filters
  connectSSE()
}

function selectEvent(event: any) {
  // Could highlight or show details
  console.log('Selected event:', event)
}

function viewDetails(event: any) {
  if (event.traceId) {
    router.push(`/trace/${event.traceId}`)
  }
}

function onHistogramClick(from: Date, to: Date) {
  // Navigate to traces view with time filter
  const params = new URLSearchParams({
    from: from.toISOString(),
    to: to.toISOString()
  })
  router.push(`/traces?${params.toString()}`)
}

function formatTimestamp(timestamp: string): string {
  const date = new Date(timestamp)
  return date.toLocaleTimeString('en-US', {
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
    fractionalSecondDigits: 3
  })
}

function calculateRate() {
  eventsPerSecond.value = eventsLastSecond
  eventsLastSecond = 0
}

// Keyboard shortcuts
function handleKeyPress(e: KeyboardEvent) {
  if (e.key === ' ' && !(e.target as HTMLElement | null)?.matches('input')) {
    e.preventDefault()
    togglePause()
  } else if (e.key === 'ArrowDown' && e.shiftKey) {
    e.preventDefault()
    toggleAutoScroll()
  } else if (e.key === 'c' && !(e.target as HTMLElement | null)?.matches('input')) {
    clearEvents()
  }
}

// Lifecycle
onMounted(() => {
  connectSSE()
  rateCalculationInterval = window.setInterval(calculateRate, 1000)
  window.addEventListener('keydown', handleKeyPress)
})

onUnmounted(() => {
  if (eventSource) {
    eventSource.close()
  }
  if (reconnectTimeout) {
    clearTimeout(reconnectTimeout)
  }
  if (rateCalculationInterval) {
    clearInterval(rateCalculationInterval)
  }
  window.removeEventListener('keydown', handleKeyPress)
})
</script>

<style scoped>
.live-tail {
  display: flex;
  flex-direction: column;
  height: 100vh;
  background: #0a0a0a;
  color: #e0e0e0;
  font-family: 'SF Mono', Monaco, 'Cascadia Code', 'Courier New', monospace;
}

.live-tail-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 1rem 1.5rem;
  background: #111;
  border-bottom: 1px solid #222;
}

.header-left {
  display: flex;
  align-items: center;
  gap: 1rem;
}

.title {
  font-size: 1.25rem;
  font-weight: 600;
  margin: 0;
}

.status-indicator {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.25rem 0.75rem;
  border-radius: 0.25rem;
  font-size: 0.75rem;
  font-weight: 600;
  text-transform: uppercase;
  background: #1a1a1a;
}

.status-indicator.connected {
  color: #10b981;
}

.status-indicator.connecting {
  color: #f59e0b;
}

.status-indicator.error {
  color: #ef4444;
}

.status-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: currentColor;
  animation: pulse 2s ease-in-out infinite;
}

@keyframes pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.5; }
}

.header-right {
  display: flex;
  align-items: center;
  gap: 1rem;
}

.filters {
  display: flex;
  align-items: center;
  gap: 0.5rem;
}

.filter-input {
  padding: 0.5rem;
  background: #1a1a1a;
  border: 1px solid #333;
  border-radius: 0.25rem;
  color: #e0e0e0;
  font-size: 0.875rem;
  width: 120px;
}

.filter-input:focus {
  outline: none;
  border-color: #3b82f6;
}

.filter-checkbox {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  font-size: 0.875rem;
  cursor: pointer;
}

.controls {
  display: flex;
  gap: 0.5rem;
}

.btn {
  padding: 0.5rem 1rem;
  background: #1a1a1a;
  border: 1px solid #333;
  border-radius: 0.25rem;
  color: #e0e0e0;
  font-size: 1rem;
  cursor: pointer;
  transition: all 0.2s;
}

.btn:hover {
  background: #222;
  border-color: #444;
}

.btn-primary {
  background: #3b82f6;
  border-color: #3b82f6;
  color: white;
}

.btn-primary:hover {
  background: #2563eb;
  border-color: #2563eb;
}

.btn-secondary {
  background: #374151;
  border-color: #4b5563;
}

.event-stream {
  flex: 1;
  overflow-y: auto;
  padding: 1rem;
  scroll-behavior: smooth;
}

.event-item {
  display: flex;
  align-items: center;
  gap: 1rem;
  padding: 0.75rem 1rem;
  background: #111;
  border: 1px solid #222;
  border-radius: 0.375rem;
  margin-bottom: 0.5rem;
  transition: all 0.2s;
  cursor: pointer;
}

.event-item:hover {
  background: #1a1a1a;
  border-color: #333;
}

.event-item.event-new {
  animation: slideIn 0.3s ease-out;
  border-color: #3b82f6;
}

@keyframes slideIn {
  from {
    opacity: 0;
    transform: translateY(-10px);
  }
  to {
    opacity: 1;
    transform: translateY(0);
  }
}

.event-item.event-error {
  border-color: #ef4444;
}

.event-time {
  font-size: 0.75rem;
  color: #6b7280;
  white-space: nowrap;
}

.event-type-badge {
  padding: 0.25rem 0.5rem;
  background: #1f2937;
  border-radius: 0.25rem;
  font-size: 0.75rem;
  font-weight: 600;
  color: #9ca3af;
  white-space: nowrap;
}

.event-content {
  flex: 1;
  min-width: 0;
}

.event-name {
  font-weight: 500;
  margin-bottom: 0.25rem;
}

.event-meta {
  display: flex;
  gap: 1rem;
  font-size: 0.75rem;
  color: #6b7280;
}

.meta-item {
  white-space: nowrap;
}

.meta-item.cost {
  color: #f59e0b;
}

.meta-item.latency {
  color: #3b82f6;
}

.meta-item.error {
  color: #ef4444;
  font-weight: 600;
}

.event-actions {
  display: flex;
  gap: 0.5rem;
}

.btn-icon {
  padding: 0.25rem 0.5rem;
  background: transparent;
  border: 1px solid #333;
  border-radius: 0.25rem;
  color: #9ca3af;
  font-size: 1rem;
  cursor: pointer;
  transition: all 0.2s;
}

.btn-icon:hover {
  background: #1a1a1a;
  color: #e0e0e0;
}

.empty-state {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  height: 100%;
  color: #6b7280;
}

.empty-state p {
  margin: 0.5rem 0;
}

.hint {
  font-size: 0.875rem;
  color: #4b5563;
}

.live-tail-footer {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 0.75rem 1.5rem;
  background: #111;
  border-top: 1px solid #222;
  font-size: 0.875rem;
}

.stats {
  display: flex;
  gap: 1.5rem;
}

.stat-item {
  color: #9ca3af;
}

.stat-item.warning {
  color: #f59e0b;
  font-weight: 600;
}

.footer-hint {
  color: #4b5563;
  font-size: 0.75rem;
}
</style>

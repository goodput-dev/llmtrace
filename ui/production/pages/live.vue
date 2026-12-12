<template>
  <div class="min-h-screen bg-gray-50 dark:bg-gray-900">
    <DashboardNav />

    <main class="ml-64 flex h-screen flex-col">
      <!-- Header -->
      <div class="flex items-center justify-between border-b border-gray-200 px-8 py-4 dark:border-gray-700">
        <div class="flex items-center gap-4">
          <h1 class="text-2xl font-bold text-gray-900 dark:text-white">
            Live Tail
          </h1>
          <UBadge
            :color="connected ? 'green' : 'red'"
            variant="subtle"
            class="flex items-center gap-1"
          >
            <span
              class="h-2 w-2 rounded-full"
              :class="connected ? 'bg-green-500 animate-pulse' : 'bg-red-500'"
            />
            {{ connected ? 'Connected' : 'Disconnected' }}
          </UBadge>
        </div>

        <div class="flex items-center gap-2">
          <UInput
            v-model="filters.search"
            icon="i-heroicons-magnifying-glass"
            placeholder="Filter by name or ID..."
            class="w-64"
          />

          <UButton
            :icon="paused ? 'i-heroicons-play' : 'i-heroicons-pause'"
            :variant="paused ? 'solid' : 'outline'"
            @click="togglePause"
          >
            {{ paused ? 'Resume' : 'Pause' }}
          </UButton>

          <UButton
            variant="outline"
            icon="i-heroicons-trash"
            @click="clearEvents"
          >
            Clear
          </UButton>
        </div>
      </div>

      <!-- Event Stream -->
      <div
        ref="eventStreamRef"
        class="flex-1 overflow-y-auto px-8 py-4"
        @scroll="handleScroll"
      >
        <div v-if="filteredEvents.length === 0" class="flex h-full items-center justify-center">
          <div class="text-center">
            <UIcon name="i-heroicons-signal" class="mx-auto h-16 w-16 text-gray-400" />
            <h3 class="mt-4 text-lg font-medium text-gray-900 dark:text-white">
              Waiting for events...
            </h3>
            <p class="mt-2 text-gray-500">
              Traces and observations will appear here in real-time
            </p>
          </div>
        </div>

        <div v-else class="space-y-2">
          <div
            v-for="event in filteredEvents"
            :key="event.id"
            :class="[
              'flex items-center gap-4 rounded-lg border p-4 transition-colors',
              event.isNew && 'animate-highlight',
              event.hasError
                ? 'border-red-200 bg-red-50 dark:border-red-800 dark:bg-red-900/20'
                : 'border-gray-200 bg-white hover:bg-gray-50 dark:border-gray-700 dark:bg-gray-800 dark:hover:bg-gray-700',
            ]"
          >
            <!-- Timestamp -->
            <span class="whitespace-nowrap font-mono text-xs text-gray-500">
              {{ formatTime(event.timestamp) }}
            </span>

            <!-- Type Badge -->
            <UBadge
              :color="getTypeColor(event.type)"
              variant="subtle"
              size="xs"
            >
              {{ event.type }}
            </UBadge>

            <!-- Content -->
            <div class="flex-1 min-w-0">
              <NuxtLink
                :to="`/traces/${event.traceId}`"
                class="font-medium text-gray-900 hover:text-blue-600 dark:text-white dark:hover:text-blue-400"
              >
                {{ event.name || 'Unnamed' }}
              </NuxtLink>
              <p class="truncate text-sm text-gray-500">
                Trace: {{ event.traceId?.substring(0, 8) }}
              </p>
            </div>

            <!-- Metrics -->
            <div class="flex items-center gap-4 text-sm text-gray-500">
              <span v-if="event.latency" class="whitespace-nowrap">
                {{ formatLatency(event.latency) }}
              </span>
              <span v-if="event.cost" class="whitespace-nowrap text-yellow-600">
                {{ formatCost(event.cost) }}
              </span>
              <UBadge v-if="event.hasError" color="red" size="xs">
                ERROR
              </UBadge>
            </div>

            <!-- View Button -->
            <NuxtLink :to="`/traces/${event.traceId}`">
              <UButton variant="ghost" size="xs" icon="i-heroicons-arrow-right" />
            </NuxtLink>
          </div>
        </div>
      </div>

      <!-- Footer Stats -->
      <div class="flex items-center justify-between border-t border-gray-200 px-8 py-3 dark:border-gray-700">
        <div class="flex items-center gap-6 text-sm text-gray-500">
          <span>Events: {{ events.length }}</span>
          <span>Rate: {{ eventsPerSecond.toFixed(1)}} /s</span>
          <span v-if="droppedCount > 0" class="text-yellow-600">
            Dropped: {{ droppedCount }}
          </span>
        </div>
        <div class="flex items-center gap-2">
          <UCheckbox
            v-model="autoScroll"
            label="Auto-scroll"
          />
        </div>
      </div>
    </main>
  </div>
</template>

<script setup lang="ts">
const config = useRuntimeConfig()

interface LiveEvent {
  id: string
  type: 'TRACE' | 'OBSERVATION'
  name?: string
  traceId?: string
  timestamp: string
  latency?: number
  cost?: number
  hasError: boolean
  isNew: boolean
}

// State
const events = ref<LiveEvent[]>([])
const connected = ref(false)
const paused = ref(false)
const autoScroll = ref(true)
const droppedCount = ref(0)
const eventsPerSecond = ref(0)
const eventStreamRef = ref<HTMLElement | null>(null)

const filters = reactive({
  search: '',
})

let eventSource: EventSource | null = null
let eventsLastSecond = 0
let rateInterval: number | null = null

// Computed
const filteredEvents = computed(() => {
  if (!filters.search) return events.value

  const query = filters.search.toLowerCase()
  return events.value.filter(
    (e) =>
      e.name?.toLowerCase().includes(query) ||
      e.traceId?.toLowerCase().includes(query)
  )
})

// Methods
function connect() {
  if (eventSource) {
    eventSource.close()
  }

  const baseUrl = config.public.apiBase as string
  eventSource = new EventSource(`${baseUrl}/api/traces/stream`)

  eventSource.onopen = () => {
    connected.value = true
  }

  eventSource.onmessage = (e) => {
    if (paused.value) return

    try {
      const data = JSON.parse(e.data)

      if (data.type === 'lag_warning') {
        droppedCount.value += data.skipped || 1
        return
      }

      const event: LiveEvent = {
        id: data.trace?.id || data.observation?.id || crypto.randomUUID(),
        type: data.type === 'trace' ? 'TRACE' : 'OBSERVATION',
        name: data.trace?.name || data.observation?.name,
        traceId: data.observation?.trace_id || data.trace?.id,
        timestamp: new Date().toISOString(),
        latency: data.observation?.latency,
        cost: data.observation?.total_cost,
        hasError: data.observation?.level === 'ERROR',
        isNew: true,
      }

      events.value.push(event)
      eventsLastSecond++

      // Limit buffer
      if (events.value.length > 500) {
        events.value.shift()
      }

      // Remove new animation
      setTimeout(() => {
        event.isNew = false
      }, 2000)

      // Auto-scroll
      if (autoScroll.value) {
        nextTick(() => {
          scrollToBottom()
        })
      }
    } catch (err) {
      console.error('Failed to parse SSE message:', err)
    }
  }

  eventSource.onerror = () => {
    connected.value = false
    // Reconnect after 3 seconds
    setTimeout(connect, 3000)
  }
}

function disconnect() {
  if (eventSource) {
    eventSource.close()
    eventSource = null
  }
  connected.value = false
}

function togglePause() {
  paused.value = !paused.value
}

function clearEvents() {
  events.value = []
  droppedCount.value = 0
}

function scrollToBottom() {
  if (eventStreamRef.value) {
    eventStreamRef.value.scrollTop = eventStreamRef.value.scrollHeight
  }
}

function handleScroll() {
  if (!eventStreamRef.value) return

  const { scrollTop, scrollHeight, clientHeight } = eventStreamRef.value
  const isAtBottom = scrollHeight - scrollTop - clientHeight < 50

  if (!isAtBottom && autoScroll.value) {
    autoScroll.value = false
  }
}

function calculateRate() {
  eventsPerSecond.value = eventsLastSecond
  eventsLastSecond = 0
}

function formatTime(timestamp: string): string {
  return new Date(timestamp).toLocaleTimeString('en-US', {
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
    fractionalSecondDigits: 3,
  })
}

function formatLatency(seconds: number): string {
  if (seconds >= 1) return `${seconds.toFixed(2)}s`
  return `${(seconds * 1000).toFixed(0)}ms`
}

function formatCost(usd: number): string {
  if (usd >= 0.01) return `$${usd.toFixed(2)}`
  return `$${usd.toFixed(4)}`
}

function getTypeColor(type: string): 'blue' | 'purple' {
  return type === 'TRACE' ? 'blue' : 'purple'
}

// Lifecycle
onMounted(() => {
  connect()
  rateInterval = window.setInterval(calculateRate, 1000)
})

onUnmounted(() => {
  disconnect()
  if (rateInterval) {
    clearInterval(rateInterval)
  }
})
</script>

<style scoped>
@keyframes highlight {
  0% {
    background-color: rgba(59, 130, 246, 0.2);
  }
  100% {
    background-color: transparent;
  }
}

.animate-highlight {
  animation: highlight 2s ease-out;
}
</style>

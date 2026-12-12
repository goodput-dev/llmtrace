<template>
  <div class="container mx-auto px-4 py-8">
    <!-- Header with WebSocket connection status -->
    <div class="mb-6 flex justify-between items-start">
      <div>
        <h1 class="text-3xl font-bold text-gray-100 mb-2">Traces</h1>
        <p class="text-gray-400">Browse and search through all recorded LLM traces</p>
      </div>
      <div class="flex items-center gap-2 text-sm">
        <div
          :class="[
            'w-2 h-2 rounded-full',
            wsConnected ? 'bg-green-500' : 'bg-red-500'
          ]"
        />
        <span class="text-gray-400">{{ wsConnected ? 'Live' : 'Disconnected' }}</span>
      </div>
    </div>

    <!-- Search Bar -->
    <div class="mb-6">
      <div class="relative">
        <input
          v-model="searchQuery"
          @input="debouncedSearch"
          type="text"
          placeholder="Search traces by name, ID, input, output, or metadata..."
          class="w-full bg-dark-surface border border-dark-border text-gray-200 rounded-lg px-4 py-3 pl-12 focus:outline-none focus:border-blue-500 transition-colors"
        />
        <svg
          class="absolute left-4 top-1/2 transform -translate-y-1/2 w-5 h-5 text-gray-400"
          fill="none"
          stroke="currentColor"
          viewBox="0 0 24 24"
        >
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z"></path>
        </svg>
        <button
          v-if="searchQuery"
          @click="clearSearch"
          class="absolute right-4 top-1/2 transform -translate-y-1/2 text-gray-400 hover:text-gray-200 transition-colors"
        >
          <svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12"></path>
          </svg>
        </button>
      </div>
    </div>

    <!-- Advanced Filters -->
    <div class="mb-6 bg-dark-surface rounded-lg border border-dark-border p-4">
      <div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-4">
        <!-- Environment Filter -->
        <div>
          <label class="block text-sm text-gray-400 mb-2">Environment</label>
          <select
            v-model="filters.environment"
            @change="applyFilters"
            class="w-full bg-dark-bg border border-dark-border text-gray-200 rounded px-3 py-2"
          >
            <option value="">All</option>
            <option value="development">Development</option>
            <option value="staging">Staging</option>
            <option value="production">Production</option>
          </select>
        </div>

        <!-- User ID Filter -->
        <div>
          <label class="block text-sm text-gray-400 mb-2">User ID</label>
          <input
            v-model="filters.user_id"
            @input="debouncedFilter"
            type="text"
            placeholder="Filter by user..."
            class="w-full bg-dark-bg border border-dark-border text-gray-200 rounded px-3 py-2"
          />
        </div>

        <!-- Session ID Filter -->
        <div>
          <label class="block text-sm text-gray-400 mb-2">Session ID</label>
          <input
            v-model="filters.session_id"
            @input="debouncedFilter"
            type="text"
            placeholder="Filter by session..."
            class="w-full bg-dark-bg border border-dark-border text-gray-200 rounded px-3 py-2"
          />
        </div>

        <!-- Limit -->
        <div>
          <label class="block text-sm text-gray-400 mb-2">Limit</label>
          <select
            v-model.number="filters.limit"
            @change="applyFilters"
            class="w-full bg-dark-bg border border-dark-border text-gray-200 rounded px-3 py-2"
          >
            <option :value="10">10</option>
            <option :value="25">25</option>
            <option :value="50">50</option>
            <option :value="100">100</option>
          </select>
        </div>
      </div>

      <!-- Clear Filters Button -->
      <div class="mt-4 flex justify-end" v-if="hasActiveFilters">
        <button
          @click="clearFilters"
          class="px-4 py-2 bg-blue-600 hover:bg-blue-700 text-white rounded transition-colors"
        >
          Clear Filters
        </button>
      </div>
    </div>

    <!-- Loading State -->
    <div v-if="loading" class="text-center py-12">
      <div class="inline-block animate-spin rounded-full h-8 w-8 border-b-2 border-blue-500"></div>
      <p class="text-gray-400 mt-4">Loading traces...</p>
    </div>

    <!-- Error State -->
    <div v-else-if="error" class="bg-red-900/20 border border-red-500 rounded-lg p-4">
      <p class="text-red-400">{{ error }}</p>
      <button
        @click="applyFilters"
        class="mt-2 px-4 py-2 bg-red-600 hover:bg-red-700 text-white rounded transition-colors"
      >
        Retry
      </button>
    </div>

    <!-- Empty State -->
    <div v-else-if="filteredTraces.length === 0 && traces.length === 0" class="text-center py-12">
      <svg class="mx-auto h-12 w-12 text-gray-600 mb-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
        <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M20 13V6a2 2 0 00-2-2H6a2 2 0 00-2 2v7m16 0v5a2 2 0 01-2 2H6a2 2 0 01-2-2v-5m16 0h-2.586a1 1 0 00-.707.293l-2.414 2.414a1 1 0 01-.707.293h-3.172a1 1 0 01-.707-.293l-2.414-2.414A1 1 0 006.586 13H4" />
      </svg>
      <p class="text-gray-400 text-lg mb-2">No traces found</p>
      <p class="text-gray-500 text-sm">
        Start sending traces from your application to see them here
      </p>
    </div>

    <!-- No Search Results -->
    <div v-else-if="filteredTraces.length === 0 && searchQuery" class="text-center py-12">
      <svg class="mx-auto h-12 w-12 text-gray-600 mb-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
        <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z"></path>
      </svg>
      <p class="text-gray-400 text-lg mb-2">No traces match your search</p>
      <p class="text-gray-500 text-sm mb-4">
        Try a different search term or clear the search
      </p>
      <button
        @click="clearSearch"
        class="px-4 py-2 bg-blue-600 hover:bg-blue-700 text-white rounded transition-colors"
      >
        Clear Search
      </button>
    </div>

    <!-- Traces List -->
    <div v-else class="space-y-4">
      <div class="flex justify-between items-center mb-2">
        <div v-if="searchQuery" class="text-sm text-gray-400">
          Showing {{ filteredTraces.length }} of {{ traces.length }} traces
        </div>
        <div v-if="selectedTraces.length > 0" class="flex gap-2 items-center">
          <span class="text-sm text-gray-400">{{ selectedTraces.length }} selected</span>
          <button
            v-if="selectedTraces.length === 2"
            @click="showComparison = true"
            class="px-3 py-1.5 bg-blue-600 hover:bg-blue-700 text-white text-sm rounded transition-colors"
          >
            Compare Traces
          </button>
          <button
            @click="selectedTraces = []"
            class="px-3 py-1.5 bg-gray-600 hover:bg-gray-700 text-white text-sm rounded transition-colors"
          >
            Clear Selection
          </button>
        </div>
      </div>
      <div
        v-for="trace in filteredTraces"
        :key="trace.id"
        :class="['trace-item', { 'trace-item--selected': isSelected(trace.id) }]"
        @click="handleTraceClick(trace)"
      >
        <div v-if="selectedTraces.length < 2" class="selection-checkbox">
          <input
            type="checkbox"
            :checked="isSelected(trace.id)"
            @click.stop="toggleSelection(trace.id)"
            class="checkbox"
          />
        </div>
        <div class="trace-content">
          <TraceCard :trace="trace" />
        </div>
      </div>
    </div>

    <!-- Comparison Modal -->
    <div v-if="showComparison && comparisonTraces.length === 2" class="modal-overlay" @click="showComparison = false">
      <div class="modal-content" @click.stop>
        <TraceComparison
          :trace-a="comparisonTraces[0]"
          :trace-b="comparisonTraces[1]"
          @close="showComparison = false"
        />
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted } from 'vue'
import { useRouter } from 'vue-router'
import { useTracesStore } from '@/stores/traces'
import { storeToRefs } from 'pinia'
import { useWebSocket } from '@/composables/useWebSocket'
import type { TraceFilter } from '@/types/trace'
import TraceCard from '@/components/TraceCard.vue'
import TraceComparison from '@/components/TraceComparison.vue'

const router = useRouter()
const tracesStore = useTracesStore()
const { traces, loading, error } = storeToRefs(tracesStore)

// Trace selection and comparison
const selectedTraces = ref<string[]>([])
const showComparison = ref(false)

// WebSocket for live updates
const { connected: wsConnected, onMessage } = useWebSocket()

// Search query
const searchQuery = ref('')

// Filters
const filters = ref<TraceFilter>({
  limit: 50
})

const hasActiveFilters = computed(() => {
  return !!(filters.value.environment || filters.value.user_id || filters.value.session_id || searchQuery.value)
})

// Client-side search filtering
const filteredTraces = computed(() => {
  if (!searchQuery.value) {
    return traces.value
  }

  const query = searchQuery.value.toLowerCase()

  return traces.value.filter(trace => {
    // Search in trace name
    if (trace.name?.toLowerCase().includes(query)) return true

    // Search in trace ID
    if (trace.id?.toLowerCase().includes(query)) return true

    // Search in user ID
    if (trace.user_id?.toLowerCase().includes(query)) return true

    // Search in session ID
    if (trace.session_id?.toLowerCase().includes(query)) return true

    // Search in project ID
    if (trace.project_id?.toLowerCase().includes(query)) return true

    // Search in tags
    if (trace.tags?.some((tag: string) => tag.toLowerCase().includes(query))) return true

    // Search in input/output (convert to string and search)
    if (trace.input) {
      const inputStr = typeof trace.input === 'string' ? trace.input : JSON.stringify(trace.input)
      if (inputStr.toLowerCase().includes(query)) return true
    }

    if (trace.output) {
      const outputStr = typeof trace.output === 'string' ? trace.output : JSON.stringify(trace.output)
      if (outputStr.toLowerCase().includes(query)) return true
    }

    // Search in metadata
    if (trace.metadata) {
      const metadataStr = JSON.stringify(trace.metadata)
      if (metadataStr.toLowerCase().includes(query)) return true
    }

    return false
  })
})

// Debounced filter application
let filterTimeout: ReturnType<typeof setTimeout> | null = null
const debouncedFilter = () => {
  if (filterTimeout) clearTimeout(filterTimeout)
  filterTimeout = setTimeout(applyFilters, 300)
}

const debouncedSearch = () => {
  // No server-side call needed, just trigger reactivity
  // The computed property will handle the filtering
}

async function applyFilters() {
  await tracesStore.fetchTraces(filters.value)
}

function clearFilters() {
  filters.value = { limit: 50 }
  searchQuery.value = ''
  applyFilters()
}

function clearSearch() {
  searchQuery.value = ''
}

function navigateToTrace(id: string) {
  router.push(`/trace/${id}`)
}

// Comparison functions
const comparisonTraces = computed(() => {
  return selectedTraces.value
    .map(id => traces.value.find(t => t.id === id))
    .filter(t => t !== undefined)
})

function isSelected(traceId: string): boolean {
  return selectedTraces.value.includes(traceId)
}

function toggleSelection(traceId: string) {
  const index = selectedTraces.value.indexOf(traceId)
  if (index > -1) {
    selectedTraces.value.splice(index, 1)
  } else if (selectedTraces.value.length < 2) {
    selectedTraces.value.push(traceId)
  }
}

function handleTraceClick(trace: any) {
  // If we have no selections, navigate to detail view
  // If we have selections, don't navigate (checkboxes handle selection)
  if (selectedTraces.value.length === 0) {
    navigateToTrace(trace.id)
  }
}

// WebSocket message handler for live updates
onMessage((message) => {
  if (message.type === 'trace_created' || message.type === 'trace_updated') {
    // Refresh traces when new ones arrive
    tracesStore.addOrUpdateTrace(message.data as any)
  }
})

onMounted(() => {
  applyFilters()
})
</script>

<style scoped>
.dark-bg {
  background-color: #0f1419;
}
.dark-surface {
  background-color: #1a1f2e;
}
.dark-border {
  border-color: #2d3748;
}

.trace-item {
  display: flex;
  gap: 0.75rem;
  align-items: flex-start;
  transition: all 0.2s;
}

.trace-item--selected {
  background: rgba(59, 130, 246, 0.1);
  border-radius: 0.5rem;
  padding: 0.5rem;
}

.selection-checkbox {
  padding-top: 1.5rem;
  flex-shrink: 0;
}

.checkbox {
  width: 1.25rem;
  height: 1.25rem;
  cursor: pointer;
  accent-color: #3b82f6;
}

.trace-content {
  flex: 1;
  min-width: 0;
}

.modal-overlay {
  position: fixed;
  top: 0;
  left: 0;
  right: 0;
  bottom: 0;
  background: rgba(0, 0, 0, 0.7);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 1000;
  padding: 2rem;
}

.modal-content {
  max-width: 90vw;
  max-height: 90vh;
  overflow: auto;
  animation: slideIn 0.2s ease-out;
}

@keyframes slideIn {
  from {
    opacity: 0;
    transform: translateY(-20px);
  }
  to {
    opacity: 1;
    transform: translateY(0);
  }
}
</style>

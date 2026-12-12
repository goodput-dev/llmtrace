<template>
  <div class="debugger">
    <!-- Sidebar -->
    <aside class="sidebar" :class="{ collapsed: sidebarCollapsed }">
      <div class="sidebar-header">
        <h1 v-if="!sidebarCollapsed" class="logo">llmtrace</h1>
        <button @click="toggleSidebar" class="collapse-btn" :title="sidebarCollapsed ? 'Expand sidebar' : 'Collapse sidebar'">
          {{ sidebarCollapsed ? '→' : '←' }}
        </button>
      </div>

      <div v-if="!sidebarCollapsed" class="sidebar-content">
        <!-- Connection status -->
        <div class="status-bar">
          <span class="status-dot" :class="{ live: connected }"></span>
          <span class="status-text">{{ connected ? 'LIVE' : 'OFFLINE' }}</span>
        </div>

        <!-- Search -->
        <div class="search-box">
          <input
            v-model="searchQuery"
            type="text"
            placeholder="search traces..."
            class="search-input"
          />
        </div>

        <!-- Trace list -->
        <div class="trace-list" ref="traceListRef">
          <div
            v-for="trace in displayedTraces"
            :key="trace.id"
            :class="['trace-item', {
              active: selectedTraces.includes(trace.id),
              comparing: comparisonMode && selectedTraces.includes(trace.id),
              new: trace._isNew
            }]"
            @click="selectTrace(trace.id, $event)"
          >
            <div class="trace-header">
              <span class="trace-name">{{ trace.name || trace.id.substring(0, 8) }}</span>
              <span v-if="trace._isNew" class="badge new">NEW</span>
            </div>
            <div class="trace-meta">
              <span class="trace-time">{{ formatTime(trace.timestamp) }}</span>
              <span v-if="trace.environment" class="trace-env">{{ trace.environment }}</span>
            </div>
            <div v-if="comparisonMode && selectedTraces.includes(trace.id)" class="compare-indicator">
              {{ selectedTraces.indexOf(trace.id) + 1 }}
            </div>
          </div>

          <div v-if="hasMore" class="load-more-indicator">
            <span class="load-more-text">scroll for more...</span>
            <span class="load-more-count">{{ displayedTraces.length }} / {{ filteredTraces.length }}</span>
          </div>

          <div v-if="filteredTraces.length === 0" class="empty-state">
            <p>no traces found</p>
          </div>
        </div>

        <!-- Actions -->
        <div class="actions">
          <button
            v-if="!comparisonMode"
            @click="enableComparisonMode"
            class="btn btn-secondary"
            :disabled="traces.length < 2"
          >
            compare traces
          </button>
          <button
            v-else
            @click="executeComparison"
            class="btn btn-primary"
            :disabled="selectedTraces.length < 2"
          >
            compare ({{ selectedTraces.length }})
          </button>
          <button
            v-if="comparisonMode"
            @click="cancelComparison"
            class="btn btn-secondary"
          >
            cancel
          </button>
        </div>
      </div>
    </aside>

    <!-- Main content -->
    <main class="main-content">
      <!-- Empty state -->
      <div v-if="!viewMode" class="main-empty">
        <div class="empty-content">
          <h2>select a trace</h2>
          <p>click a trace from the sidebar to inspect</p>
          <p class="hint">⌘K to open command palette</p>
        </div>
      </div>

      <!-- Single trace view -->
      <div v-else-if="viewMode === 'single' && currentTraceData" class="trace-view">
        <TraceDetailPanel :trace-data="currentTraceData" :trace-id="selectedTraces[0]" />
      </div>

      <!-- Comparison view -->
      <div v-else-if="viewMode === 'compare' && comparisonData.length === 2" class="comparison-view">
        <div class="comparison-header">
          <h2>trace comparison</h2>
          <button @click="exitComparison" class="btn-close">×</button>
        </div>
        <div class="comparison-panels">
          <TraceDetailPanel
            v-for="(data, index) in comparisonData"
            :key="data.trace.id"
            :trace-data="data"
            :trace-id="data.trace.id"
            :comparison-index="index + 1"
            class="comparison-panel"
          />
        </div>
      </div>

      <!-- Loading state -->
      <div v-else-if="loading" class="main-loading">
        <div class="loading-spinner"></div>
        <p>loading trace data...</p>
      </div>
    </main>

    <!-- Command Palette -->
    <CommandPalette
      :is-open="commandPaletteOpen"
      :traces="traces"
      :on-refresh="fetchTraces"
      :on-clear-filters="clearFilters"
      :on-navigate-to-trace="selectTraceFromPalette"
      :on-filter-environment="setEnvironmentFilter"
      @close="commandPaletteOpen = false"
    />
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, watch } from 'vue'
import { useRouter, useRoute } from 'vue-router'
import { useTraces } from '../composables/useTraces'
import TraceDetailPanel from '../components/TraceDetailPanel.vue'
import CommandPalette from '../components/CommandPalette.vue'

const router = useRouter()
const route = useRoute()
const { traces, connected, fetchTraces } = useTraces()

// Sidebar state
const sidebarCollapsed = ref(false)
const searchQuery = ref('')
const environmentFilter = ref('')
const displayedCount = ref(50) // Initially show 50 traces
const traceListRef = ref<HTMLElement | null>(null)

// Selection state
const selectedTraces = ref<string[]>([])
const comparisonMode = ref(false)
const viewMode = ref<'single' | 'compare' | null>(null)
const commandPaletteOpen = ref(false)

// Trace data
const currentTraceData = ref<any>(null)
const comparisonData = ref<any[]>([])
const loading = ref(false)

// Filtered traces
const filteredTraces = computed(() => {
  let result = traces.value

  if (searchQuery.value) {
    const query = searchQuery.value.toLowerCase()
    result = result.filter(trace =>
      trace.name?.toLowerCase().includes(query) ||
      trace.id.toLowerCase().includes(query) ||
      trace.tags?.some(tag => tag.toLowerCase().includes(query))
    )
  }

  if (environmentFilter.value) {
    result = result.filter(trace => trace.environment === environmentFilter.value)
  }

  return result
})

// Displayed traces with infinite scroll
const displayedTraces = computed(() => {
  return filteredTraces.value.slice(0, displayedCount.value)
})

const hasMore = computed(() => {
  return filteredTraces.value.length > displayedCount.value
})

// Initialize from URL
watch(() => route.params, async (params) => {
  if (params.id) {
    // Single trace view: /trace/:id
    await selectTrace(params.id as string)
  } else if (params.ids) {
    // Comparison view: /compare/:id1/:id2
    const ids = (params.ids as string).split(',')
    if (ids.length === 2) {
      selectedTraces.value = ids
      comparisonMode.value = true
      await loadComparison()
    }
  } else {
    // Home view
    selectedTraces.value = []
    comparisonMode.value = false
    viewMode.value = null
  }
}, { immediate: true })

async function selectTrace(traceId: string, _event?: MouseEvent) {
  if (comparisonMode.value) {
    // In comparison mode, allow selecting multiple traces
    if (selectedTraces.value.includes(traceId)) {
      selectedTraces.value = selectedTraces.value.filter(id => id !== traceId)
    } else if (selectedTraces.value.length < 2) {
      selectedTraces.value.push(traceId)
    }
  } else {
    // Normal mode: select single trace
    selectedTraces.value = [traceId]
    viewMode.value = 'single'

    // Update URL
    router.push(`/trace/${traceId}`)

    // Load trace data
    await loadTraceData(traceId)
  }
}

async function loadTraceData(traceId: string) {
  loading.value = true
  try {
    const response = await fetch(`/api/traces/${traceId}`)
    if (!response.ok) throw new Error('Failed to fetch trace')

    const trace = await response.json()

    // Fetch observations
    const obsResponse = await fetch(`/api/traces/${traceId}/observations`)
    if (!obsResponse.ok) throw new Error('Failed to fetch observations')

    const observations = await obsResponse.json()

    currentTraceData.value = { trace, observations }
  } catch (e) {
    console.error('Error loading trace:', e)
    currentTraceData.value = null
  } finally {
    loading.value = false
  }
}

async function loadComparison() {
  if (selectedTraces.value.length !== 2) return

  loading.value = true
  viewMode.value = 'compare'

  try {
    const results = await Promise.all(
      selectedTraces.value.map(async (traceId) => {
        const traceResponse = await fetch(`/api/traces/${traceId}`)
        const trace = await traceResponse.json()

        const obsResponse = await fetch(`/api/traces/${traceId}/observations`)
        const observations = await obsResponse.json()

        return { trace, observations }
      })
    )

    comparisonData.value = results

    // Update URL
    router.push(`/compare/${selectedTraces.value.join(',')}`)
  } catch (e) {
    console.error('Error loading comparison:', e)
    comparisonData.value = []
  } finally {
    loading.value = false
  }
}

function enableComparisonMode() {
  comparisonMode.value = true
  selectedTraces.value = []
}

function executeComparison() {
  if (selectedTraces.value.length === 2) {
    loadComparison()
  }
}

function cancelComparison() {
  comparisonMode.value = false
  selectedTraces.value = []
}

function exitComparison() {
  comparisonMode.value = false
  selectedTraces.value = []
  viewMode.value = null
  router.push('/')
}

function selectTraceFromPalette(traceId: string) {
  selectTrace(traceId)
}

function clearFilters() {
  searchQuery.value = ''
  environmentFilter.value = ''
}

function setEnvironmentFilter(env: string) {
  environmentFilter.value = env
}

function toggleSidebar() {
  sidebarCollapsed.value = !sidebarCollapsed.value
}

function formatTime(timestamp: string | null): string {
  if (!timestamp) return '-'

  try {
    const date = new Date(timestamp)
    const now = new Date()
    const diff = now.getTime() - date.getTime()
    const seconds = Math.floor(diff / 1000)
    const minutes = Math.floor(seconds / 60)
    const hours = Math.floor(minutes / 60)

    if (seconds < 60) return `${seconds}s`
    if (minutes < 60) return `${minutes}m`
    if (hours < 24) return `${hours}h`

    return date.toLocaleTimeString('en-US', { hour: '2-digit', minute: '2-digit' })
  } catch (e) {
    return timestamp
  }
}

// Infinite scroll handler
function handleTraceListScroll(event: Event) {
  const element = event.target as HTMLElement
  const scrollTop = element.scrollTop
  const scrollHeight = element.scrollHeight
  const clientHeight = element.clientHeight

  // Load more when scrolled to 80% of the list
  if (scrollTop + clientHeight >= scrollHeight * 0.8 && hasMore.value) {
    displayedCount.value += 30 // Load 30 more traces
  }
}

// Reset displayed count when search or filter changes
watch([searchQuery, environmentFilter], () => {
  displayedCount.value = 50
})

// Keyboard shortcuts
function handleKeyDown(event: KeyboardEvent) {
  if ((event.metaKey || event.ctrlKey) && event.key === 'k') {
    event.preventDefault()
    commandPaletteOpen.value = true
  }
}

onMounted(() => {
  window.addEventListener('keydown', handleKeyDown)

  // Attach scroll listener to trace list
  if (traceListRef.value) {
    traceListRef.value.addEventListener('scroll', handleTraceListScroll)
  }
})

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeyDown)

  if (traceListRef.value) {
    traceListRef.value.removeEventListener('scroll', handleTraceListScroll)
  }
})
</script>

<style scoped>
@import url('https://fonts.googleapis.com/css2?family=Fira+Code:wght@400;500;600;700&display=swap');

* {
  box-sizing: border-box;
}

.debugger {
  display: flex;
  height: 100vh;
  background: #0a0e14;
  color: #c7cdd8;
  font-family: 'Fira Code', monospace;
  font-size: 13px;
  line-height: 1.4;
  overflow: hidden;
}

/* Sidebar */
.sidebar {
  width: 320px;
  background: #0d1117;
  border-right: 1px solid #1c2128;
  display: flex;
  flex-direction: column;
  transition: width 0.2s ease;
}

.sidebar.collapsed {
  width: 48px;
}

.sidebar-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 16px;
  border-bottom: 1px solid #1c2128;
  min-height: 56px;
}

.sidebar.collapsed .sidebar-header {
  justify-content: center;
  padding: 12px;
}

.logo {
  font-size: 16px;
  font-weight: 700;
  color: #00d4aa;
  margin: 0;
  letter-spacing: -0.5px;
}

.collapse-btn {
  background: none;
  border: none;
  color: #8b949e;
  cursor: pointer;
  padding: 4px 8px;
  font-family: 'Fira Code', monospace;
  font-size: 14px;
}

.collapse-btn:hover {
  color: #c7cdd8;
}

.sidebar-content {
  display: flex;
  flex-direction: column;
  flex: 1;
  overflow: hidden;
}

.status-bar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 12px 16px;
  background: #161b22;
  border-bottom: 1px solid #1c2128;
}

.status-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: #ff6b6b;
  animation: pulse 2s ease-in-out infinite;
}

.status-dot.live {
  background: #00d4aa;
}

@keyframes pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.5; }
}

.status-text {
  font-size: 11px;
  font-weight: 600;
  color: #8b949e;
  letter-spacing: 1px;
}

.search-box {
  padding: 12px 16px;
  border-bottom: 1px solid #1c2128;
}

.search-input {
  width: 100%;
  padding: 8px 12px;
  background: #161b22;
  border: 1px solid #1c2128;
  border-radius: 4px;
  color: #c7cdd8;
  font-family: 'Fira Code', monospace;
  font-size: 12px;
}

.search-input:focus {
  outline: none;
  border-color: #00d4aa;
}

.search-input::placeholder {
  color: #484f58;
}

.trace-list {
  flex: 1;
  overflow-y: auto;
  padding: 8px;
}

.trace-item {
  position: relative;
  padding: 12px;
  margin-bottom: 4px;
  background: #161b22;
  border: 1px solid #1c2128;
  border-radius: 4px;
  cursor: pointer;
  transition: all 0.15s ease;
}

.trace-item:hover {
  background: #1c2128;
  border-color: #30363d;
}

.trace-item.active {
  background: #162a21;
  border-color: #00d4aa;
  box-shadow: inset 0 0 0 1px #00d4aa50;
}

.trace-item.new {
  animation: traceHighlight 0.6s ease-out;
}

@keyframes traceHighlight {
  0% { background: #1a3a3a; border-color: #00d4aa; }
  100% { background: #161b22; border-color: #1c2128; }
}

.trace-item.comparing {
  background: #1a2332;
  border-color: #ffa500;
}

.compare-indicator {
  position: absolute;
  top: 8px;
  right: 8px;
  width: 20px;
  height: 20px;
  background: #ffa500;
  color: #0a0e14;
  border-radius: 50%;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 11px;
  font-weight: 700;
}

.trace-header {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 6px;
}

.trace-name {
  font-weight: 600;
  color: #c7cdd8;
  font-size: 13px;
}

.badge {
  padding: 2px 6px;
  border-radius: 3px;
  font-size: 9px;
  font-weight: 700;
  letter-spacing: 0.5px;
}

.badge.new {
  background: #00d4aa;
  color: #0a0e14;
}

.trace-meta {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 11px;
  color: #8b949e;
}

.trace-time {
  font-family: 'Fira Code', monospace;
}

.trace-env {
  padding: 2px 6px;
  background: #1c2128;
  border-radius: 3px;
  color: #ffa500;
}

.actions {
  padding: 12px 16px;
  border-top: 1px solid #1c2128;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.btn {
  padding: 10px 16px;
  border: 1px solid;
  border-radius: 4px;
  font-family: 'Fira Code', monospace;
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
  transition: all 0.15s ease;
}

.btn-primary {
  background: #00d4aa;
  border-color: #00d4aa;
  color: #0a0e14;
}

.btn-primary:hover:not(:disabled) {
  background: #00ffcc;
  border-color: #00ffcc;
}

.btn-secondary {
  background: #161b22;
  border-color: #1c2128;
  color: #c7cdd8;
}

.btn-secondary:hover:not(:disabled) {
  background: #1c2128;
  border-color: #30363d;
}

.btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.empty-state {
  padding: 32px 16px;
  text-align: center;
  color: #484f58;
}

.load-more-indicator {
  padding: 16px 12px;
  margin: 8px;
  text-align: center;
  background: #161b22;
  border: 1px solid #1c2128;
  border-radius: 4px;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.load-more-text {
  font-size: 11px;
  color: #00d4aa;
  font-weight: 500;
}

.load-more-count {
  font-size: 10px;
  color: #8b949e;
}

/* Main content */
.main-content {
  flex: 1;
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

.main-empty,
.main-loading {
  display: flex;
  align-items: center;
  justify-content: center;
  flex: 1;
}

.empty-content {
  text-align: center;
  color: #484f58;
}

.empty-content h2 {
  font-size: 20px;
  font-weight: 600;
  color: #8b949e;
  margin: 0 0 8px 0;
}

.empty-content p {
  margin: 4px 0;
}

.empty-content .hint {
  margin-top: 16px;
  color: #00d4aa;
  font-size: 12px;
}

.loading-spinner {
  width: 32px;
  height: 32px;
  border: 3px solid #1c2128;
  border-top-color: #00d4aa;
  border-radius: 50%;
  animation: spin 0.8s linear infinite;
}

@keyframes spin {
  to { transform: rotate(360deg); }
}

.trace-view {
  flex: 1;
  overflow: hidden;
}

.comparison-view {
  flex: 1;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.comparison-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 16px 20px;
  background: #0d1117;
  border-bottom: 1px solid #1c2128;
}

.comparison-header h2 {
  font-size: 16px;
  font-weight: 600;
  color: #ffa500;
  margin: 0;
}

.btn-close {
  background: none;
  border: none;
  color: #8b949e;
  font-size: 24px;
  cursor: pointer;
  padding: 0;
  width: 32px;
  height: 32px;
  display: flex;
  align-items: center;
  justify-content: center;
}

.btn-close:hover {
  color: #c7cdd8;
  background: #1c2128;
  border-radius: 4px;
}

.comparison-panels {
  flex: 1;
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 1px;
  background: #1c2128;
  overflow: hidden;
}

.comparison-panel {
  background: #0a0e14;
  overflow: auto;
}

/* Scrollbar styling */
::-webkit-scrollbar {
  width: 8px;
  height: 8px;
}

::-webkit-scrollbar-track {
  background: #0a0e14;
}

::-webkit-scrollbar-thumb {
  background: #1c2128;
  border-radius: 4px;
}

::-webkit-scrollbar-thumb:hover {
  background: #30363d;
}
</style>

<template>
  <div class="trace-list">
    <!-- Header with connection status -->
    <div class="header">
      <h2 class="text-2xl font-bold text-white">LLMTrace - Traces</h2>
      <div class="header-controls">
        <div class="keyboard-help">
          <svg fill="none" stroke="currentColor" viewBox="0 0 24 24" class="keyboard-icon">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 6V4m0 2a2 2 0 100 4m0-4a2 2 0 110 4m-6 8a2 2 0 100-4m0 4a2 2 0 110-4m0 4v2m0-6V4m6 6v10m6-2a2 2 0 100-4m0 4a2 2 0 110-4m0 4v2m0-6V4"></path>
          </svg>
          <span class="help-text">
            <kbd>⌘K</kbd> Commands · <kbd>↑</kbd><kbd>↓</kbd> Navigate · <kbd>Enter</kbd> Open · <kbd>/</kbd> Search
          </span>
        </div>
        <div class="connection-status">
          <span
            :class="['status-indicator', connected ? 'connected' : 'disconnected']"
            :title="connected ? 'WebSocket connected' : 'WebSocket disconnected'"
          ></span>
          <span class="status-text">
            {{ connected ? 'Live' : 'Disconnected' }}
          </span>
        </div>
      </div>
    </div>

    <!-- Search and filter bar -->
    <div class="filter-bar">
      <div class="search-box">
        <svg class="search-icon" fill="none" stroke="currentColor" viewBox="0 0 24 24">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z"></path>
        </svg>
        <input
          v-model="searchQuery"
          type="text"
          placeholder="Search traces by name, ID, or tags..."
          class="search-input"
        />
        <button v-if="searchQuery" @click="searchQuery = ''" class="clear-button">
          <svg fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12"></path>
          </svg>
        </button>
      </div>

      <div class="filter-controls">
        <select v-model="environmentFilter" class="filter-select">
          <option value="">All Environments</option>
          <option value="development">Development</option>
          <option value="staging">Staging</option>
          <option value="production">Production</option>
        </select>

        <select v-model="publicFilter" class="filter-select">
          <option value="">All Visibility</option>
          <option value="public">Public Only</option>
          <option value="private">Private Only</option>
        </select>

        <button
          v-if="searchQuery || environmentFilter || publicFilter"
          @click="clearFilters"
          class="clear-filters-button"
        >
          Clear Filters
        </button>
      </div>
    </div>

    <!-- Loading state -->
    <div v-if="loading" class="loading">
      <div class="spinner"></div>
      <p>Loading traces...</p>
    </div>

    <!-- Error state -->
    <div v-else-if="error" class="error">
      <p class="error-message">{{ error }}</p>
      <button @click="fetchTraces" class="retry-button">Retry</button>
    </div>

    <!-- Empty state -->
    <div v-else-if="traces.length === 0" class="empty-state">
      <p class="text-gray-400">No traces yet. Start tracing your LLM application!</p>
    </div>

    <!-- No results state -->
    <div v-else-if="filteredTraces.length === 0" class="empty-state">
      <p class="text-gray-400">No traces match your filters.</p>
      <button @click="clearFilters" class="retry-button">Clear Filters</button>
    </div>

    <!-- Trace table -->
    <div v-else class="table-container">
      <table class="trace-table">
        <thead>
          <tr>
            <th>Name</th>
            <th>Timestamp</th>
            <th>Environment</th>
            <th>User</th>
            <th>Tags</th>
            <th>Public</th>
          </tr>
        </thead>
        <tbody>
          <tr
            v-for="(trace, index) in filteredTraces"
            :key="trace.id"
            :class="['trace-row', {
              'trace-new': trace._isNew,
              'trace-selected': selectedIndex === index
            }]"
          >
            <td class="trace-name">
              <div class="name-cell">
                <router-link :to="`/traces/${trace.id}`" class="trace-link">
                  {{ trace.name || trace.id.substring(0, 8) }}
                </router-link>
                <div class="status-badges">
                  <span v-if="trace._isNew" class="badge badge-new" title="New trace">
                    NEW
                  </span>
                </div>
              </div>
            </td>
            <td class="timestamp">
              {{ formatTimestamp(trace.timestamp) }}
            </td>
            <td class="environment">
              <span :class="['env-badge', trace.environment]">
                {{ trace.environment || 'unknown' }}
              </span>
            </td>
            <td class="user-id">
              {{ trace.user_id || '-' }}
            </td>
            <td class="tags">
              <span v-if="trace.tags && trace.tags.length > 0" class="tag-list">
                <span v-for="tag in trace.tags" :key="tag" class="tag">
                  {{ tag }}
                </span>
              </span>
              <span v-else class="text-gray-500">-</span>
            </td>
            <td class="public">
              <span :class="['public-badge', trace.public ? 'public' : 'private']">
                {{ trace.public ? 'Public' : 'Private' }}
              </span>
            </td>
          </tr>
        </tbody>
      </table>
    </div>

    <!-- Stats footer -->
    <div class="footer">
      <div class="stats">
        <span class="stat">
          <span class="stat-value">{{ filteredTraces.length }}</span>
          <span class="stat-label">{{ filteredTraces.length === traces.length ? 'Total Traces' : 'Filtered Traces' }}</span>
        </span>
        <span v-if="filteredTraces.length !== traces.length" class="stat">
          <span class="stat-value text-gray-400">{{ traces.length }}</span>
          <span class="stat-label">Total</span>
        </span>
      </div>
    </div>

    <!-- Command Palette -->
    <CommandPalette
      :is-open="commandPaletteOpen"
      :traces="traces"
      :on-refresh="fetchTraces"
      :on-clear-filters="clearFilters"
      :on-navigate-to-trace="navigateToTrace"
      :on-filter-environment="setEnvironmentFilter"
      @close="commandPaletteOpen = false"
    />
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted } from 'vue'
import { useRouter } from 'vue-router'
import { useTraces } from '../composables/useTraces'
import CommandPalette from './CommandPalette.vue'

const router = useRouter()
const { traces, loading, error, connected, fetchTraces } = useTraces()

// Selected trace index for keyboard navigation
const selectedIndex = ref(-1)

// Command palette state
const commandPaletteOpen = ref(false)

// Filter state
const searchQuery = ref('')
const environmentFilter = ref('')
const publicFilter = ref('')

// Computed filtered traces
const filteredTraces = computed(() => {
  let result = traces.value

  // Search filter
  if (searchQuery.value) {
    const query = searchQuery.value.toLowerCase()
    result = result.filter(trace => {
      const nameMatch = trace.name?.toLowerCase().includes(query)
      const idMatch = trace.id.toLowerCase().includes(query)
      const tagMatch = trace.tags?.some(tag => tag.toLowerCase().includes(query))
      return nameMatch || idMatch || tagMatch
    })
  }

  // Environment filter
  if (environmentFilter.value) {
    result = result.filter(trace => trace.environment === environmentFilter.value)
  }

  // Public/Private filter
  if (publicFilter.value) {
    const isPublic = publicFilter.value === 'public'
    result = result.filter(trace => trace.public === isPublic)
  }

  return result
})

function clearFilters() {
  searchQuery.value = ''
  environmentFilter.value = ''
  publicFilter.value = ''
}

// Command palette actions
function navigateToTrace(traceId: string) {
  router.push(`/traces/${traceId}`)
}

function setEnvironmentFilter(env: string) {
  environmentFilter.value = env
}

function formatTimestamp(timestamp: string | null): string {
  if (!timestamp) return '-'

  try {
    const date = new Date(timestamp)
    const now = new Date()
    const diff = now.getTime() - date.getTime()
    const seconds = Math.floor(diff / 1000)
    const minutes = Math.floor(seconds / 60)
    const hours = Math.floor(minutes / 60)
    const days = Math.floor(hours / 24)

    if (seconds < 60) return `${seconds}s ago`
    if (minutes < 60) return `${minutes}m ago`
    if (hours < 24) return `${hours}h ago`
    if (days < 7) return `${days}d ago`

    return date.toLocaleDateString()
  } catch (e) {
    return timestamp
  }
}

// Keyboard shortcuts handler
function handleKeyDown(event: KeyboardEvent) {
  // Command palette shortcut (Cmd/Ctrl+K)
  if ((event.metaKey || event.ctrlKey) && event.key === 'k') {
    event.preventDefault()
    commandPaletteOpen.value = true
    return
  }

  // Don't handle shortcuts if user is typing in an input
  if (event.target instanceof HTMLInputElement || event.target instanceof HTMLTextAreaElement) {
    // Escape key clears focus and search
    if (event.key === 'Escape') {
      (event.target as HTMLElement).blur()
      searchQuery.value = ''
      selectedIndex.value = -1
    }
    return
  }

  switch (event.key) {
    case 'ArrowDown':
      event.preventDefault()
      if (selectedIndex.value < filteredTraces.value.length - 1) {
        selectedIndex.value++
        scrollToSelected()
      }
      break

    case 'ArrowUp':
      event.preventDefault()
      if (selectedIndex.value > 0) {
        selectedIndex.value--
        scrollToSelected()
      } else if (selectedIndex.value === -1 && filteredTraces.value.length > 0) {
        selectedIndex.value = 0
        scrollToSelected()
      }
      break

    case 'Enter':
      event.preventDefault()
      if (selectedIndex.value >= 0 && selectedIndex.value < filteredTraces.value.length) {
        const trace = filteredTraces.value[selectedIndex.value]
        router.push(`/traces/${trace.id}`)
      }
      break

    case '/':
      event.preventDefault()
      const searchInput = document.querySelector('.search-input') as HTMLInputElement
      searchInput?.focus()
      break

    case 'r':
      event.preventDefault()
      fetchTraces()
      break

    case 'c':
      event.preventDefault()
      clearFilters()
      selectedIndex.value = -1
      break

    case 'Escape':
      event.preventDefault()
      selectedIndex.value = -1
      break
  }
}

function scrollToSelected() {
  // Scroll the selected row into view
  setTimeout(() => {
    const rows = document.querySelectorAll('.trace-row')
    if (rows[selectedIndex.value]) {
      rows[selectedIndex.value].scrollIntoView({ block: 'nearest', behavior: 'smooth' })
    }
  }, 0)
}

// Setup keyboard shortcuts
onMounted(() => {
  window.addEventListener('keydown', handleKeyDown)
})

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeyDown)
})
</script>

<style scoped>
.trace-list {
  padding: 1.5rem;
  background-color: #0f172a;
  min-height: 100vh;
  color: white;
}

.header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 2rem;
}

.header-controls {
  display: flex;
  align-items: center;
  gap: 1rem;
}

.keyboard-help {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.5rem 1rem;
  background-color: #1e293b;
  border-radius: 0.5rem;
}

.keyboard-icon {
  width: 1rem;
  height: 1rem;
  color: #94a3b8;
}

.help-text {
  font-size: 0.75rem;
  color: #94a3b8;
  display: flex;
  align-items: center;
  gap: 0.375rem;
}

.help-text kbd {
  padding: 0.125rem 0.375rem;
  background-color: #334155;
  border: 1px solid #475569;
  border-radius: 0.25rem;
  font-family: monospace;
  font-size: 0.75rem;
  color: #cbd5e1;
  box-shadow: 0 1px 0 #1e293b;
}

.connection-status {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.5rem 1rem;
  background-color: #1e293b;
  border-radius: 0.5rem;
}

.status-indicator {
  width: 0.75rem;
  height: 0.75rem;
  border-radius: 50%;
  animation: pulse 2s cubic-bezier(0.4, 0, 0.6, 1) infinite;
}

.status-indicator.connected {
  background-color: #10b981;
}

.status-indicator.disconnected {
  background-color: #ef4444;
}

.status-text {
  font-size: 0.875rem;
  color: #94a3b8;
}

.loading {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  padding: 4rem;
  gap: 1rem;
}

.spinner {
  width: 3rem;
  height: 3rem;
  border: 4px solid #1e293b;
  border-top-color: #3b82f6;
  border-radius: 50%;
  animation: spin 1s linear infinite;
}

@keyframes spin {
  to { transform: rotate(360deg); }
}

@keyframes pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.5; }
}

.error {
  padding: 2rem;
  text-align: center;
}

.error-message {
  color: #ef4444;
  margin-bottom: 1rem;
}

.retry-button {
  padding: 0.5rem 1.5rem;
  background-color: #3b82f6;
  color: white;
  border: none;
  border-radius: 0.5rem;
  cursor: pointer;
  transition: background-color 0.2s;
}

.retry-button:hover {
  background-color: #2563eb;
}

.empty-state {
  padding: 4rem;
  text-align: center;
}

.table-container {
  background-color: #1e293b;
  border-radius: 0.75rem;
  overflow: hidden;
  box-shadow: 0 4px 6px -1px rgba(0, 0, 0, 0.1);
}

.trace-table {
  width: 100%;
  border-collapse: collapse;
}

.trace-table thead {
  background-color: #334155;
}

.trace-table th {
  padding: 1rem;
  text-align: left;
  font-weight: 600;
  font-size: 0.875rem;
  color: #cbd5e1;
  text-transform: uppercase;
  letter-spacing: 0.05em;
}

.trace-row {
  border-bottom: 1px solid #334155;
  transition: background-color 0.2s;
}

.trace-row:hover {
  background-color: #2d3748;
}

/* DevTools-style highlight for new traces */
.trace-row.trace-new {
  animation: highlightNew 0.6s ease-out;
  background-color: rgba(59, 130, 246, 0.15);
}

@keyframes highlightNew {
  0% {
    background-color: rgba(59, 130, 246, 0.4);
    border-left: 3px solid #3b82f6;
  }
  100% {
    background-color: rgba(59, 130, 246, 0.15);
    border-left: 3px solid transparent;
  }
}

/* DevTools-style selection for keyboard navigation */
.trace-row.trace-selected {
  background-color: #1e3a8a !important;
  border-left: 3px solid #60a5fa;
  box-shadow: inset 0 0 0 1px rgba(96, 165, 250, 0.3);
}

.trace-row.trace-selected:hover {
  background-color: #1e40af !important;
}

.trace-row td {
  padding: 1rem;
}

.trace-name {
  font-weight: 500;
}

.name-cell {
  display: flex;
  align-items: center;
  gap: 0.75rem;
}

.status-badges {
  display: flex;
  gap: 0.375rem;
  align-items: center;
}

.badge {
  display: inline-flex;
  align-items: center;
  padding: 0.125rem 0.5rem;
  font-size: 0.625rem;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.05em;
  border-radius: 0.25rem;
  white-space: nowrap;
}

.badge-new {
  background-color: #3b82f6;
  color: white;
  animation: badgePulse 2s ease-in-out infinite;
}

@keyframes badgePulse {
  0%, 100% {
    opacity: 1;
  }
  50% {
    opacity: 0.7;
  }
}

.trace-link {
  color: #60a5fa;
  text-decoration: none;
  transition: color 0.2s;
}

.trace-link:hover {
  color: #93c5fd;
  text-decoration: underline;
}

.timestamp {
  color: #94a3b8;
  font-size: 0.875rem;
}

.env-badge {
  display: inline-block;
  padding: 0.25rem 0.75rem;
  border-radius: 9999px;
  font-size: 0.75rem;
  font-weight: 500;
}

.env-badge.development {
  background-color: #3b82f6;
  color: white;
}

.env-badge.production {
  background-color: #10b981;
  color: white;
}

.env-badge.staging {
  background-color: #f59e0b;
  color: white;
}

.tag-list {
  display: flex;
  gap: 0.5rem;
  flex-wrap: wrap;
}

.tag {
  display: inline-block;
  padding: 0.25rem 0.5rem;
  background-color: #475569;
  color: #e2e8f0;
  border-radius: 0.25rem;
  font-size: 0.75rem;
}

.public-badge {
  display: inline-block;
  padding: 0.25rem 0.75rem;
  border-radius: 9999px;
  font-size: 0.75rem;
  font-weight: 500;
}

.public-badge.public {
  background-color: #059669;
  color: white;
}

.public-badge.private {
  background-color: #64748b;
  color: white;
}

.footer {
  margin-top: 2rem;
  padding: 1.5rem;
  background-color: #1e293b;
  border-radius: 0.75rem;
}

.stats {
  display: flex;
  gap: 2rem;
}

.stat {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
}

.stat-value {
  font-size: 2rem;
  font-weight: 700;
  color: #3b82f6;
}

.stat-label {
  font-size: 0.875rem;
  color: #94a3b8;
  text-transform: uppercase;
  letter-spacing: 0.05em;
}

.filter-bar {
  display: flex;
  flex-direction: column;
  gap: 1rem;
  margin-bottom: 1.5rem;
  padding: 1.5rem;
  background-color: #1e293b;
  border-radius: 0.75rem;
}

.search-box {
  position: relative;
  flex: 1;
}

.search-icon {
  position: absolute;
  left: 1rem;
  top: 50%;
  transform: translateY(-50%);
  width: 1.25rem;
  height: 1.25rem;
  color: #64748b;
  pointer-events: none;
}

.search-input {
  width: 100%;
  padding: 0.75rem 1rem 0.75rem 3rem;
  background-color: #0f172a;
  border: 2px solid #334155;
  border-radius: 0.5rem;
  color: #e2e8f0;
  font-size: 0.875rem;
  transition: border-color 0.2s;
}

.search-input:focus {
  outline: none;
  border-color: #3b82f6;
}

.search-input::placeholder {
  color: #64748b;
}

.clear-button {
  position: absolute;
  right: 0.75rem;
  top: 50%;
  transform: translateY(-50%);
  padding: 0.25rem;
  background: none;
  border: none;
  color: #64748b;
  cursor: pointer;
  transition: color 0.2s;
}

.clear-button:hover {
  color: #cbd5e1;
}

.clear-button svg {
  width: 1.25rem;
  height: 1.25rem;
}

.filter-controls {
  display: flex;
  gap: 1rem;
  flex-wrap: wrap;
}

.filter-select {
  padding: 0.75rem 1rem;
  background-color: #0f172a;
  border: 2px solid #334155;
  border-radius: 0.5rem;
  color: #e2e8f0;
  font-size: 0.875rem;
  cursor: pointer;
  transition: border-color 0.2s;
}

.filter-select:focus {
  outline: none;
  border-color: #3b82f6;
}

.filter-select option {
  background-color: #1e293b;
  color: #e2e8f0;
}

.clear-filters-button {
  padding: 0.75rem 1.5rem;
  background-color: #475569;
  color: white;
  border: none;
  border-radius: 0.5rem;
  font-size: 0.875rem;
  font-weight: 500;
  cursor: pointer;
  transition: background-color 0.2s;
}

.clear-filters-button:hover {
  background-color: #64748b;
}

.text-gray-400 {
  color: #9ca3af;
}
</style>

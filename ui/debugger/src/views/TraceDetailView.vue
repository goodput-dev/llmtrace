<template>
  <div class="trace-detail">
    <div class="header">
      <router-link to="/" class="back-button">
        ← Back to Traces
      </router-link>
      <h2 class="text-2xl font-bold text-white">Trace Detail</h2>
      <div v-if="trace" class="export-controls">
        <FixWithAiButton :trace="trace" :observations="observations" />
        <button @click="exportAsJSON" class="export-button">
          <svg fill="none" stroke="currentColor" viewBox="0 0 24 24" class="button-icon">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 10v6m0 0l-3-3m3 3l3-3m2 8H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z"></path>
          </svg>
          Export JSON
        </button>
        <button @click="exportAsCSV" class="export-button">
          <svg fill="none" stroke="currentColor" viewBox="0 0 24 24" class="button-icon">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 10v6m0 0l-3-3m3 3l3-3m2 8H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z"></path>
          </svg>
          Export CSV
        </button>
      </div>
    </div>

    <!-- Loading state -->
    <div v-if="loading" class="loading">
      <div class="spinner"></div>
      <p>Loading trace details...</p>
    </div>

    <!-- Error state -->
    <div v-else-if="error" class="error">
      <p class="error-message">{{ error }}</p>
      <button @click="fetchTraceDetail" class="retry-button">Retry</button>
    </div>

    <!-- Trace details -->
    <div v-else-if="trace" class="content">
      <!-- Statistics card -->
      <div class="stats-card">
        <h3 class="card-title">Performance Metrics</h3>
        <div class="stats-grid">
          <div class="stat-item">
            <div class="stat-value">{{ traceStats.totalDuration }}</div>
            <div class="stat-label">Total Duration</div>
          </div>
          <div class="stat-item">
            <div class="stat-value cost">{{ traceStats.totalCost }}</div>
            <div class="stat-label">Total Cost</div>
          </div>
          <div class="stat-item">
            <div class="stat-value">{{ traceStats.totalTokens }}</div>
            <div class="stat-label">Total Tokens</div>
          </div>
          <div class="stat-item">
            <div class="stat-value">{{ observations.length }}</div>
            <div class="stat-label">Observations</div>
          </div>
        </div>
        <div v-if="Object.keys(traceStats.byType).length > 0" class="type-breakdown">
          <h4 class="breakdown-title">By Type</h4>
          <div class="type-chips">
            <div v-for="(count, type) in traceStats.byType" :key="type" class="type-chip">
              <span :class="['type-dot', getObservationTypeColor(type)]"></span>
              <span class="type-name">{{ type }}</span>
              <span class="type-count">{{ count }}</span>
            </div>
          </div>
        </div>
        <div v-if="traceStats.errorCount > 0" class="error-summary">
          <svg fill="none" stroke="currentColor" viewBox="0 0 24 24" class="error-icon">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z"></path>
          </svg>
          <span class="error-text">{{ traceStats.errorCount }} error{{ traceStats.errorCount > 1 ? 's' : '' }} detected</span>
        </div>
      </div>

      <!-- Trace info card -->
      <div class="trace-info-card">
        <h3 class="card-title">Trace Information</h3>
        <div class="info-grid">
          <div class="info-item">
            <span class="info-label">Name:</span>
            <span class="info-value">{{ trace.name || '-' }}</span>
          </div>
          <div class="info-item">
            <span class="info-label">ID:</span>
            <div class="id-with-copy">
              <span class="info-value font-mono">{{ trace.id }}</span>
              <button @click="copyId(trace.id)" class="copy-id-button" :title="copiedId ? 'Copied!' : 'Copy ID'">
                <svg v-if="!copiedId" fill="none" stroke="currentColor" viewBox="0 0 24 24" class="icon-small">
                  <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M8 16H6a2 2 0 01-2-2V6a2 2 0 012-2h8a2 2 0 012 2v2m-6 12h8a2 2 0 002-2v-8a2 2 0 00-2-2h-8a2 2 0 00-2 2v8a2 2 0 002 2z"></path>
                </svg>
                <svg v-else fill="none" stroke="currentColor" viewBox="0 0 24 24" class="icon-small">
                  <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M5 13l4 4L19 7"></path>
                </svg>
              </button>
            </div>
          </div>
          <div class="info-item">
            <span class="info-label">Environment:</span>
            <span :class="['env-badge', trace.environment]">{{ trace.environment || 'unknown' }}</span>
          </div>
          <div class="info-item">
            <span class="info-label">User:</span>
            <span class="info-value">{{ trace.user_id || '-' }}</span>
          </div>
          <div v-if="trace?.tags && trace.tags.length > 0" class="info-item">
            <span class="info-label">Tags:</span>
            <span class="tag-list">
              <span v-for="tag in trace.tags" :key="tag" class="tag">{{ tag }}</span>
            </span>
          </div>
        </div>
      </div>

      <!-- Timing waterfall -->
      <TimingWaterfall
        v-if="observations.length > 0"
        :observations="observations"
        :formatDuration="formatDuration"
        :getObservationTypeColor="getObservationTypeColor"
      />

      <!-- Observations tree -->
      <div class="observations-section">
        <div class="observations-header">
          <h3 class="section-title">
            Observations
            <span class="count-badge">{{ observations.length }}</span>
          </h3>
          <div v-if="observations.length > 0" class="tree-controls">
            <button @click="expandAll" class="control-button">
              <svg fill="none" stroke="currentColor" viewBox="0 0 24 24" class="button-icon">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 4v16m8-8H4"></path>
              </svg>
              Expand All
            </button>
            <button @click="collapseAll" class="control-button">
              <svg fill="none" stroke="currentColor" viewBox="0 0 24 24" class="button-icon">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M20 12H4"></path>
              </svg>
              Collapse All
            </button>
          </div>
        </div>

        <div v-if="observations.length === 0" class="empty-state">
          <p>No observations found for this trace.</p>
        </div>

        <div v-else class="observations-tree">
          <ObservationTreeNode
            v-for="node in observationTree"
            :key="node.id"
            :node="node"
            :expandedState="expandedState"
            :formatDuration="formatDuration"
            :formatCost="formatCost"
            :getObservationTypeColor="getObservationTypeColor"
            :getLevelColor="getLevelColor"
          />
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { onMounted, ref, reactive, watch, computed } from 'vue'
import { useRoute } from 'vue-router'
import { useTraceDetail } from '../composables/useTraceDetail'
import ObservationTreeNode from '../components/ObservationTreeNode.vue'
import TimingWaterfall from '../components/TimingWaterfall.vue'
import FixWithAiButton from '../components/FixWithAiButton.vue'

const route = useRoute()
const id = route.params.id
const traceId = (Array.isArray(id) ? id[0] : id) || ''

const {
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
} = useTraceDetail(traceId)

// Compute trace statistics
const traceStats = computed(() => {
  if (observations.value.length === 0) {
    return {
      totalDuration: '-',
      totalCost: '-',
      totalTokens: 0,
      errorCount: 0,
      byType: {} as Record<string, number>
    }
  }

  let maxEndTime = 0
  let minStartTime = Infinity
  let totalCost = 0
  let totalTokens = 0
  let errorCount = 0
  const byType: Record<string, number> = {}

  observations.value.forEach(obs => {
    // Track time range
    const startTime = new Date(obs.start_time).getTime()
    if (startTime < minStartTime) minStartTime = startTime

    if (obs.end_time) {
      const endTime = new Date(obs.end_time).getTime()
      if (endTime > maxEndTime) maxEndTime = endTime
    }

    // Sum costs
    if (obs.total_cost) {
      totalCost += obs.total_cost
    }

    // Sum tokens
    totalTokens += obs.total_usage || 0

    // Count errors
    if (obs.level === 'ERROR') {
      errorCount++
    }

    // Count by type
    const type = obs.observation_type
    byType[type] = (byType[type] || 0) + 1
  })

  const duration = maxEndTime > 0 ? maxEndTime - minStartTime : undefined

  return {
    totalDuration: formatDuration(duration),
    totalCost: totalCost > 0 ? formatCost(totalCost) : '-',
    totalTokens: totalTokens.toLocaleString(),
    errorCount,
    byType
  }
})

// Track expanded state of all nodes
const expandedState = reactive<Record<string, boolean>>({})

// Copy functionality
const copiedId = ref(false)

async function copyId(id: string) {
  try {
    await navigator.clipboard.writeText(id)
    copiedId.value = true
    setTimeout(() => {
      copiedId.value = false
    }, 2000)
  } catch (err) {
    console.error('Failed to copy ID:', err)
  }
}

// Collect all node IDs recursively
function collectNodeIds(nodes: any[]): string[] {
  const ids: string[] = []
  for (const node of nodes) {
    ids.push(node.id)
    if (node.children && node.children.length > 0) {
      ids.push(...collectNodeIds(node.children))
    }
  }
  return ids
}

function expandAll() {
  const allIds = collectNodeIds(observationTree.value)
  allIds.forEach(id => {
    expandedState[id] = true
  })
}

function collapseAll() {
  const allIds = collectNodeIds(observationTree.value)
  allIds.forEach(id => {
    expandedState[id] = false
  })
}

// Reset expanded state when observation tree changes
watch(observationTree, () => {
  // Clear old state
  Object.keys(expandedState).forEach(key => {
    delete expandedState[key]
  })
})

// Export functions
function downloadFile(content: string, filename: string, contentType: string) {
  const blob = new Blob([content], { type: contentType })
  const url = URL.createObjectURL(blob)
  const link = document.createElement('a')
  link.href = url
  link.download = filename
  document.body.appendChild(link)
  link.click()
  document.body.removeChild(link)
  URL.revokeObjectURL(url)
}

function exportAsJSON() {
  if (!trace.value) return

  const exportData = {
    trace: trace.value,
    observations: observations.value,
    statistics: {
      totalDuration: traceStats.value.totalDuration,
      totalCost: traceStats.value.totalCost,
      totalTokens: traceStats.value.totalTokens,
      errorCount: traceStats.value.errorCount,
      observationsByType: traceStats.value.byType
    }
  }

  const jsonString = JSON.stringify(exportData, null, 2)
  const filename = `trace-${trace.value.id}-${new Date().toISOString().split('T')[0]}.json`
  downloadFile(jsonString, filename, 'application/json')
}

function exportAsCSV() {
  if (!trace.value || observations.value.length === 0) return

  // CSV headers
  const headers = [
    'ID',
    'Name',
    'Type',
    'Level',
    'Start Time',
    'End Time',
    'Duration (ms)',
    'Model',
    'Latency (ms)',
    'TTFT (ms)',
    'Input Tokens',
    'Output Tokens',
    'Total Tokens',
    'Input Cost',
    'Output Cost',
    'Total Cost',
    'Status Message',
    'Parent ID'
  ]

  // Convert observations to CSV rows
  const rows = observations.value.map(obs => {
    const duration = obs.end_time
      ? new Date(obs.end_time).getTime() - new Date(obs.start_time).getTime()
      : ''

    return [
      obs.id,
      obs.name || '',
      obs.observation_type,
      obs.level,
      obs.start_time,
      obs.end_time || '',
      duration,
      obs.model || '',
      obs.latency || '',
      obs.time_to_first_token || '',
      obs.input_usage || 0,
      obs.output_usage || 0,
      obs.total_usage || 0,
      obs.input_cost || '',
      obs.output_cost || '',
      obs.total_cost || '',
      obs.status_message || '',
      obs.parent_observation_id || ''
    ].map(field => {
      // Escape quotes and wrap in quotes if contains comma or quote
      const stringField = String(field)
      if (stringField.includes(',') || stringField.includes('"') || stringField.includes('\n')) {
        return `"${stringField.replace(/"/g, '""')}"`
      }
      return stringField
    }).join(',')
  })

  const csvContent = [headers.join(','), ...rows].join('\n')
  const filename = `trace-${trace.value.id}-${new Date().toISOString().split('T')[0]}.csv`
  downloadFile(csvContent, filename, 'text/csv')
}

onMounted(() => {
  if (traceId) {
    fetchTraceDetail()
  }
})
</script>

<style scoped>
.trace-detail {
  padding: 1.5rem;
  background-color: #0f172a;
  min-height: 100vh;
  color: white;
}

.header {
  display: flex;
  align-items: center;
  gap: 2rem;
  margin-bottom: 2rem;
}

.back-button {
  color: #60a5fa;
  text-decoration: none;
  font-weight: 500;
  transition: color 0.2s;
}

.back-button:hover {
  color: #93c5fd;
}

.export-controls {
  display: flex;
  gap: 0.75rem;
  margin-left: auto;
}

.export-button {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.5rem 1rem;
  background-color: #334155;
  color: #e2e8f0;
  border: none;
  border-radius: 0.5rem;
  font-size: 0.875rem;
  font-weight: 500;
  cursor: pointer;
  transition: background-color 0.2s;
}

.export-button:hover {
  background-color: #475569;
}

.button-icon {
  width: 1rem;
  height: 1rem;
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

.content {
  display: flex;
  flex-direction: column;
  gap: 2rem;
}

.stats-card {
  background-color: #1e293b;
  border-radius: 0.75rem;
  padding: 1.5rem;
  border: 2px solid #334155;
}

.stats-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
  gap: 1.5rem;
  margin-bottom: 1.5rem;
}

.stat-item {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
}

.stat-value {
  font-size: 2rem;
  font-weight: 700;
  color: #3b82f6;
  line-height: 1;
}

.stat-value.cost {
  color: #fbbf24;
}

.stat-label {
  font-size: 0.875rem;
  color: #94a3b8;
  text-transform: uppercase;
  letter-spacing: 0.05em;
}

.type-breakdown {
  padding-top: 1rem;
  border-top: 1px solid #334155;
  margin-bottom: 1rem;
}

.breakdown-title {
  font-size: 0.875rem;
  font-weight: 600;
  color: #cbd5e1;
  margin-bottom: 0.75rem;
  text-transform: uppercase;
  letter-spacing: 0.05em;
}

.type-chips {
  display: flex;
  gap: 0.75rem;
  flex-wrap: wrap;
}

.type-chip {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.5rem 0.75rem;
  background-color: #0f172a;
  border-radius: 0.5rem;
  border: 1px solid #334155;
}

.type-dot {
  width: 0.75rem;
  height: 0.75rem;
  border-radius: 50%;
}

.type-name {
  font-size: 0.75rem;
  font-weight: 600;
  color: #cbd5e1;
  text-transform: uppercase;
}

.type-count {
  font-size: 0.75rem;
  font-weight: 500;
  color: #94a3b8;
  background-color: #1e293b;
  padding: 0.125rem 0.5rem;
  border-radius: 9999px;
}

.error-summary {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  padding: 0.75rem 1rem;
  background-color: #7f1d1d;
  border: 1px solid #991b1b;
  border-radius: 0.5rem;
  margin-top: 1rem;
}

.error-icon {
  width: 1.25rem;
  height: 1.25rem;
  color: #fca5a5;
  flex-shrink: 0;
}

.error-text {
  font-size: 0.875rem;
  font-weight: 500;
  color: #fecaca;
}

.trace-info-card {
  background-color: #1e293b;
  border-radius: 0.75rem;
  padding: 1.5rem;
}

.card-title {
  font-size: 1.25rem;
  font-weight: 600;
  margin-bottom: 1rem;
  color: #cbd5e1;
}

.info-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(250px, 1fr));
  gap: 1rem;
}

.info-item {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
}

.info-label {
  font-size: 0.875rem;
  color: #94a3b8;
  font-weight: 500;
}

.info-value {
  color: #cbd5e1;
}

.id-with-copy {
  display: flex;
  align-items: center;
  gap: 0.5rem;
}

.copy-id-button {
  display: flex;
  align-items: center;
  padding: 0.25rem;
  background-color: #334155;
  border: none;
  border-radius: 0.25rem;
  color: #cbd5e1;
  cursor: pointer;
  transition: background-color 0.2s;
}

.copy-id-button:hover {
  background-color: #475569;
}

.icon-small {
  width: 0.875rem;
  height: 0.875rem;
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

.observations-section {
  background-color: #1e293b;
  border-radius: 0.75rem;
  padding: 1.5rem;
}

.observations-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 1.5rem;
  gap: 1rem;
  flex-wrap: wrap;
}

.section-title {
  font-size: 1.25rem;
  font-weight: 600;
  color: #cbd5e1;
  display: flex;
  align-items: center;
  gap: 0.75rem;
  margin: 0;
}

.tree-controls {
  display: flex;
  gap: 0.75rem;
}

.control-button {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.5rem 1rem;
  background-color: #334155;
  color: #e2e8f0;
  border: none;
  border-radius: 0.5rem;
  font-size: 0.875rem;
  font-weight: 500;
  cursor: pointer;
  transition: background-color 0.2s;
}

.control-button:hover {
  background-color: #475569;
}

.button-icon {
  width: 1rem;
  height: 1rem;
}

.count-badge {
  background-color: #3b82f6;
  color: white;
  padding: 0.25rem 0.75rem;
  border-radius: 9999px;
  font-size: 0.875rem;
  font-weight: 500;
}

.empty-state {
  padding: 3rem;
  text-align: center;
  color: #64748b;
}

.observations-tree {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
}
</style>

<template>
  <div class="public-trace-view">
    <!-- Loading state -->
    <div v-if="loading" class="loading-container">
      <div class="loading-spinner"></div>
      <p>Loading shared trace...</p>
    </div>

    <!-- Error state -->
    <div v-else-if="error" class="error-container">
      <div class="error-icon">
        <svg fill="none" stroke="currentColor" viewBox="0 0 24 24">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z" />
        </svg>
      </div>
      <h2 class="error-title">{{ errorTitle }}</h2>
      <p class="error-message">{{ error }}</p>
    </div>

    <!-- Shared trace content -->
    <div v-else-if="sharedTrace" class="trace-content">
      <!-- Header -->
      <div class="trace-header">
        <div class="header-content">
          <div class="branding">
            <span class="brand-name">LLMTrace</span>
            <span class="shared-badge">Shared</span>
          </div>
          <h1 class="trace-title">{{ sharedTrace.title || sharedTrace.trace.name || 'Trace' }}</h1>
          <div class="trace-meta">
            <span class="meta-item">
              <svg fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 8v4l3 3m6-3a9 9 0 11-18 0 9 9 0 0118 0z" />
              </svg>
              Shared {{ formatDate(sharedTrace.shared_at) }}
            </span>
            <span v-if="sharedTrace.trace.environment" class="meta-item environment">
              {{ sharedTrace.trace.environment }}
            </span>
          </div>
        </div>
      </div>

      <!-- Metrics summary -->
      <div class="metrics-bar">
        <div class="metric">
          <span class="metric-label">Duration</span>
          <span class="metric-value">{{ formatDuration(traceDuration) }}</span>
        </div>
        <div class="metric">
          <span class="metric-label">Observations</span>
          <span class="metric-value">{{ sharedTrace.observations.length }}</span>
        </div>
        <div class="metric" v-if="totalCost > 0">
          <span class="metric-label">Cost</span>
          <span class="metric-value">${{ totalCost.toFixed(4) }}</span>
        </div>
        <div class="metric" v-if="totalTokens > 0">
          <span class="metric-label">Tokens</span>
          <span class="metric-value">{{ totalTokens.toLocaleString() }}</span>
        </div>
      </div>

      <!-- Observations tree -->
      <div class="observations-section">
        <h2 class="section-title">Observations</h2>
        <div class="observations-tree">
          <div
            v-for="obs in sortedObservations"
            :key="obs.id"
            :class="['observation-node', { highlighted: obs.id === sharedTrace.highlight_span_id }]"
            :style="{ marginLeft: `${getDepth(obs) * 24}px` }"
          >
            <div class="obs-header">
              <span :class="['obs-type', obs.observation_type.toLowerCase()]">
                {{ obs.observation_type }}
              </span>
              <span class="obs-name">{{ obs.name || obs.id.substring(0, 8) }}</span>
              <span v-if="obs.model" class="obs-model">{{ obs.model }}</span>
              <span v-if="obs.duration" class="obs-duration">{{ formatDuration(obs.duration) }}</span>
            </div>

            <!-- Expanded details for highlighted observation -->
            <div v-if="obs.id === sharedTrace.highlight_span_id || expandedObs.has(obs.id)" class="obs-details">
              <div v-if="obs.input" class="detail-block">
                <h4 class="detail-label">Input</h4>
                <pre class="detail-content">{{ formatJson(obs.input) }}</pre>
              </div>
              <div v-if="obs.output" class="detail-block">
                <h4 class="detail-label">Output</h4>
                <pre class="detail-content">{{ formatJson(obs.output) }}</pre>
              </div>
              <div v-if="obs.total_cost || obs.total_usage" class="detail-metrics">
                <span v-if="obs.total_cost" class="detail-metric">
                  Cost: ${{ obs.total_cost.toFixed(6) }}
                </span>
                <span v-if="obs.total_usage" class="detail-metric">
                  Tokens: {{ obs.total_usage }}
                </span>
              </div>
            </div>

            <button
              v-if="obs.input || obs.output"
              class="expand-btn"
              @click="toggleExpand(obs.id)"
            >
              {{ expandedObs.has(obs.id) ? 'Collapse' : 'Expand' }}
            </button>
          </div>
        </div>
      </div>

      <!-- Footer -->
      <div class="public-footer">
        <p>
          Powered by <a href="https://github.com/anthropics/llmtrace" target="_blank" rel="noopener">LLMTrace</a>
        </p>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted } from 'vue'
import { useRoute } from 'vue-router'

interface Trace {
  id: string
  name?: string
  environment?: string
  created_at: string
  updated_at: string
}

interface Observation {
  id: string
  trace_id: string
  parent_observation_id?: string
  name?: string
  observation_type: string
  start_time: string
  end_time?: string
  model?: string
  input?: any
  output?: any
  total_cost?: number
  total_usage?: number
  duration?: number
}

interface SharedTraceView {
  trace: Trace
  observations: Observation[]
  highlight_span_id?: string
  title?: string
  shared_at: string
}

const route = useRoute()

// State
const loading = ref(true)
const error = ref('')
const errorTitle = ref('Error')
const sharedTrace = ref<SharedTraceView | null>(null)
const expandedObs = ref(new Set<string>())

// Computed
const traceDuration = computed(() => {
  if (!sharedTrace.value) return 0
  const obs = sharedTrace.value.observations
  if (obs.length === 0) return 0

  const startTimes = obs.map(o => new Date(o.start_time).getTime())
  const endTimes = obs.map(o => o.end_time ? new Date(o.end_time).getTime() : new Date(o.start_time).getTime())

  return Math.max(...endTimes) - Math.min(...startTimes)
})

const totalCost = computed(() => {
  if (!sharedTrace.value) return 0
  return sharedTrace.value.observations.reduce((sum, obs) => sum + (obs.total_cost || 0), 0)
})

const totalTokens = computed(() => {
  if (!sharedTrace.value) return 0
  return sharedTrace.value.observations.reduce((sum, obs) => sum + (obs.total_usage || 0), 0)
})

const sortedObservations = computed(() => {
  if (!sharedTrace.value) return []
  return [...sharedTrace.value.observations].sort((a, b) => {
    return new Date(a.start_time).getTime() - new Date(b.start_time).getTime()
  })
})

// Methods
async function fetchSharedTrace() {
  const linkId = route.params.linkId as string
  if (!linkId) {
    error.value = 'No share link ID provided'
    loading.value = false
    return
  }

  try {
    const response = await fetch(`/api/share/${linkId}`)

    if (response.ok) {
      sharedTrace.value = await response.json()

      // Auto-expand highlighted observation
      if (sharedTrace.value?.highlight_span_id) {
        expandedObs.value.add(sharedTrace.value.highlight_span_id)
      }
    } else if (response.status === 404) {
      errorTitle.value = 'Not Found'
      error.value = 'This share link does not exist or has been removed.'
    } else if (response.status === 410) {
      errorTitle.value = 'Link Expired'
      error.value = 'This share link has expired or been revoked.'
    } else {
      const data = await response.json()
      error.value = data.error || 'Failed to load shared trace'
    }
  } catch (err) {
    error.value = 'Failed to connect to server'
    console.error('Failed to fetch shared trace:', err)
  } finally {
    loading.value = false
  }
}

function getDepth(obs: Observation): number {
  if (!obs.parent_observation_id || !sharedTrace.value) return 0

  let depth = 0
  let currentId: string | undefined = obs.parent_observation_id

  while (currentId && depth < 10) {
    const parent = sharedTrace.value.observations.find(o => o.id === currentId)
    if (parent) {
      depth++
      currentId = parent.parent_observation_id
    } else {
      break
    }
  }

  return depth
}

function toggleExpand(obsId: string) {
  if (expandedObs.value.has(obsId)) {
    expandedObs.value.delete(obsId)
  } else {
    expandedObs.value.add(obsId)
  }
}

function formatDuration(ms: number): string {
  if (ms < 1000) {
    return `${ms.toFixed(0)}ms`
  } else if (ms < 60000) {
    return `${(ms / 1000).toFixed(2)}s`
  } else {
    return `${(ms / 60000).toFixed(1)}m`
  }
}

function formatDate(dateStr: string): string {
  const date = new Date(dateStr)
  return date.toLocaleDateString('en-US', {
    month: 'short',
    day: 'numeric',
    year: 'numeric',
    hour: '2-digit',
    minute: '2-digit'
  })
}

function formatJson(obj: any): string {
  if (typeof obj === 'string') return obj
  return JSON.stringify(obj, null, 2)
}

// Lifecycle
onMounted(() => {
  fetchSharedTrace()
})
</script>

<style scoped>
.public-trace-view {
  min-height: 100vh;
  background: #0a0e14;
  color: #e0e0e0;
}

.loading-container,
.error-container {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  min-height: 100vh;
  text-align: center;
  padding: 2rem;
}

.loading-spinner {
  width: 48px;
  height: 48px;
  border: 3px solid #1c2128;
  border-top-color: #3b82f6;
  border-radius: 50%;
  animation: spin 1s linear infinite;
}

@keyframes spin {
  to { transform: rotate(360deg); }
}

.error-icon {
  width: 64px;
  height: 64px;
  color: #ef4444;
  margin-bottom: 1rem;
}

.error-icon svg {
  width: 100%;
  height: 100%;
}

.error-title {
  font-size: 1.5rem;
  font-weight: 600;
  color: #e0e0e0;
  margin: 0 0 0.5rem 0;
}

.error-message {
  color: #6b7280;
  margin: 0;
}

.trace-content {
  max-width: 1200px;
  margin: 0 auto;
  padding: 2rem;
}

.trace-header {
  margin-bottom: 2rem;
  padding-bottom: 1.5rem;
  border-bottom: 1px solid #1c2128;
}

.branding {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  margin-bottom: 1rem;
}

.brand-name {
  font-size: 0.875rem;
  font-weight: 600;
  color: #3b82f6;
}

.shared-badge {
  padding: 0.125rem 0.5rem;
  background: #3b82f620;
  border: 1px solid #3b82f650;
  border-radius: 9999px;
  font-size: 0.75rem;
  color: #3b82f6;
}

.trace-title {
  font-size: 1.5rem;
  font-weight: 600;
  color: #e0e0e0;
  margin: 0 0 0.75rem 0;
}

.trace-meta {
  display: flex;
  align-items: center;
  gap: 1rem;
  flex-wrap: wrap;
}

.meta-item {
  display: flex;
  align-items: center;
  gap: 0.375rem;
  font-size: 0.875rem;
  color: #6b7280;
}

.meta-item svg {
  width: 1rem;
  height: 1rem;
}

.meta-item.environment {
  padding: 0.125rem 0.5rem;
  background: #1c2128;
  border-radius: 4px;
  color: #9ca3af;
}

.metrics-bar {
  display: flex;
  gap: 2rem;
  padding: 1.25rem;
  background: #111;
  border: 1px solid #1c2128;
  border-radius: 8px;
  margin-bottom: 2rem;
}

.metric {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
}

.metric-label {
  font-size: 0.75rem;
  color: #6b7280;
  text-transform: uppercase;
  letter-spacing: 0.05em;
}

.metric-value {
  font-size: 1.25rem;
  font-weight: 600;
  color: #e0e0e0;
}

.observations-section {
  margin-bottom: 2rem;
}

.section-title {
  font-size: 1rem;
  font-weight: 600;
  color: #e0e0e0;
  margin: 0 0 1rem 0;
}

.observations-tree {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
}

.observation-node {
  padding: 1rem;
  background: #111;
  border: 1px solid #1c2128;
  border-radius: 8px;
  transition: all 0.2s;
}

.observation-node.highlighted {
  background: #162a21;
  border-color: #00d4aa50;
  box-shadow: 0 0 0 1px #00d4aa30;
}

.obs-header {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  flex-wrap: wrap;
}

.obs-type {
  padding: 0.125rem 0.5rem;
  border-radius: 4px;
  font-size: 0.75rem;
  font-weight: 500;
  text-transform: uppercase;
}

.obs-type.generation {
  background: #3b82f620;
  color: #3b82f6;
}

.obs-type.span {
  background: #8b5cf620;
  color: #8b5cf6;
}

.obs-type.tool {
  background: #f59e0b20;
  color: #f59e0b;
}

.obs-type.agent {
  background: #10b98120;
  color: #10b981;
}

.obs-name {
  font-weight: 500;
  color: #e0e0e0;
}

.obs-model {
  font-size: 0.75rem;
  color: #6b7280;
  padding: 0.125rem 0.5rem;
  background: #1c2128;
  border-radius: 4px;
}

.obs-duration {
  font-size: 0.75rem;
  color: #6b7280;
  margin-left: auto;
}

.obs-details {
  margin-top: 1rem;
  padding-top: 1rem;
  border-top: 1px solid #1c2128;
}

.detail-block {
  margin-bottom: 1rem;
}

.detail-label {
  font-size: 0.75rem;
  font-weight: 600;
  color: #6b7280;
  text-transform: uppercase;
  margin: 0 0 0.5rem 0;
}

.detail-content {
  padding: 0.75rem;
  background: #0a0e14;
  border: 1px solid #1c2128;
  border-radius: 6px;
  font-family: monospace;
  font-size: 0.75rem;
  color: #9ca3af;
  overflow-x: auto;
  white-space: pre-wrap;
  word-break: break-word;
  max-height: 200px;
  overflow-y: auto;
  margin: 0;
}

.detail-metrics {
  display: flex;
  gap: 1rem;
}

.detail-metric {
  font-size: 0.75rem;
  color: #6b7280;
}

.expand-btn {
  margin-top: 0.75rem;
  padding: 0.25rem 0.75rem;
  background: transparent;
  border: 1px solid #1c2128;
  border-radius: 4px;
  color: #6b7280;
  font-size: 0.75rem;
  cursor: pointer;
  transition: all 0.2s;
}

.expand-btn:hover {
  border-color: #3b82f6;
  color: #3b82f6;
}

.public-footer {
  padding: 2rem;
  text-align: center;
  border-top: 1px solid #1c2128;
  color: #6b7280;
  font-size: 0.875rem;
}

.public-footer a {
  color: #3b82f6;
  text-decoration: none;
}

.public-footer a:hover {
  text-decoration: underline;
}
</style>

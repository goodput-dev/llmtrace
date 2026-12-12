<template>
  <div class="trace-panel">
    <div class="panel-header">
      <div class="trace-info">
        <h3 class="trace-title">
          <span v-if="comparisonIndex" class="compare-num">{{ comparisonIndex }}</span>
          {{ traceData.trace.name || traceData.trace.id.substring(0, 8) }}
        </h3>
        <div class="trace-stats">
          <span class="stat">{{ formatDuration(stats.totalDuration) }}</span>
          <span v-if="stats.totalCost" class="stat cost">{{ formatCost(stats.totalCost) }}</span>
          <span class="stat">{{ stats.observationCount }} ops</span>
          <span v-if="stats.errorCount > 0" class="stat error">{{ stats.errorCount }} errors</span>
        </div>
      </div>
      <div class="panel-actions">
        <button @click="exportJSON" class="action-btn" title="export json">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor">
            <path d="M4 16v1a3 3 0 003 3h10a3 3 0 003-3v-1m-4-4l-4 4m0 0l-4-4m4 4V4" stroke-width="2" stroke-linecap="round"/>
          </svg>
        </button>
        <button @click="copyURL" class="action-btn" title="copy url">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor">
            <path d="M8 16H6a2 2 0 01-2-2V6a2 2 0 012-2h8a2 2 0 012 2v2m-6 12h8a2 2 0 002-2v-8a2 2 0 00-2-2h-8a2 2 0 00-2 2v8a2 2 0 002 2z" stroke-width="2" stroke-linecap="round"/>
          </svg>
        </button>
      </div>
    </div>

    <div class="panel-content">
      <!-- Stats Summary Card -->
      <section class="section stats-card">
        <div class="stat-group">
          <div class="stat-item">
            <span class="stat-label">duration</span>
            <span class="stat-value primary">{{ formatDuration(stats.totalDuration) }}</span>
          </div>
          <div v-if="stats.totalCost" class="stat-item">
            <span class="stat-label">cost</span>
            <span class="stat-value cost">{{ formatCost(stats.totalCost) }}</span>
          </div>
          <div class="stat-item">
            <span class="stat-label">operations</span>
            <span class="stat-value">{{ stats.observationCount }}</span>
          </div>
          <div v-if="stats.errorCount > 0" class="stat-item">
            <span class="stat-label">errors</span>
            <span class="stat-value error">{{ stats.errorCount }}</span>
          </div>
        </div>
      </section>

      <!-- Metadata section -->
      <section class="section">
        <h4 class="section-title">metadata</h4>
        <div class="metadata-grid">
          <div class="metadata-row">
            <span class="label">id</span>
            <span class="value mono">{{ traceData.trace.id }}</span>
          </div>
          <div v-if="traceData.trace.timestamp" class="metadata-row">
            <span class="label">timestamp</span>
            <span class="value">{{ new Date(traceData.trace.timestamp).toLocaleString() }}</span>
          </div>
          <div v-if="traceData.trace.environment" class="metadata-row">
            <span class="label">environment</span>
            <span class="value env">{{ traceData.trace.environment }}</span>
          </div>
          <div v-if="traceData.trace.user_id" class="metadata-row">
            <span class="label">user_id</span>
            <span class="value mono">{{ traceData.trace.user_id }}</span>
          </div>
          <div v-if="traceData.trace.tags && traceData.trace.tags.length > 0" class="metadata-row">
            <span class="label">tags</span>
            <span class="value tags">
              <span v-for="tag in traceData.trace.tags" :key="tag" class="tag">{{ tag }}</span>
            </span>
          </div>
        </div>
      </section>

      <!-- Observations tree -->
      <section class="section">
        <h4 class="section-title">observations ({{ tree.length }})</h4>
        <div v-if="tree.length === 0" class="empty">no observations</div>
        <div v-else class="observations-tree">
          <ObservationTreeNode
            v-for="node in tree"
            :key="node.id"
            :node="node"
            :expanded-state="expandedState"
            :format-duration="formatDuration"
            :format-cost="formatCost"
            :get-observation-type-color="getObservationTypeColor"
            :get-level-color="getLevelColor"
          />
        </div>
      </section>

      <!-- Performance timeline -->
      <section v-if="traceData.observations.length > 0" class="section">
        <h4 class="section-title">timeline</h4>
        <TimingWaterfall
          :observations="traceData.observations"
          :format-duration="formatDuration"
          :get-observation-type-color="getObservationTypeColor"
        />
      </section>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, reactive } from 'vue'
import ObservationTreeNode from './ObservationTreeNode.vue'
import TimingWaterfall from './TimingWaterfall.vue'

interface Props {
  traceData: any
  traceId: string
  comparisonIndex?: number
}

const props = defineProps<Props>()

const expandedState = reactive<Record<string, boolean>>({})

// Build observation tree
const tree = computed(() => {
  const observations = props.traceData.observations || []
  const map = new Map()
  const roots: any[] = []

  // First pass: create nodes
  observations.forEach((obs: any) => {
    map.set(obs.id, {
      ...obs,
      children: [],
      depth: 0,
      duration: obs.end_time
        ? new Date(obs.end_time).getTime() - new Date(obs.start_time).getTime()
        : 0
    })
  })

  // Second pass: build tree
  observations.forEach((obs: any) => {
    const node = map.get(obs.id)
    if (obs.parent_observation_id && map.has(obs.parent_observation_id)) {
      const parent = map.get(obs.parent_observation_id)
      parent.children.push(node)
      node.depth = parent.depth + 1
    } else {
      roots.push(node)
    }
  })

  // Sort by start time
  const sortNodes = (nodes: any[]) => {
    nodes.sort((a, b) => new Date(a.start_time).getTime() - new Date(b.start_time).getTime())
    nodes.forEach(node => {
      if (node.children.length > 0) {
        sortNodes(node.children)
      }
    })
  }

  sortNodes(roots)
  return roots
})

// Calculate stats
const stats = computed(() => {
  const observations = props.traceData.observations || []

  let totalDuration = 0
  let totalCost = 0
  let errorCount = 0

  observations.forEach((obs: any) => {
    if (obs.end_time) {
      const duration = new Date(obs.end_time).getTime() - new Date(obs.start_time).getTime()
      totalDuration = Math.max(totalDuration, duration)
    }
    if (obs.total_cost) {
      totalCost += obs.total_cost
    }
    if (obs.level === 'ERROR') {
      errorCount++
    }
  })

  return {
    totalDuration,
    totalCost,
    observationCount: observations.length,
    errorCount
  }
})

function formatDuration(ms: number | undefined): string {
  if (!ms) return '0ms'
  if (ms < 1000) return `${Math.round(ms)}ms`
  return `${(ms / 1000).toFixed(2)}s`
}

function formatCost(cost: number | null | undefined): string {
  if (!cost) return '$0.00'
  return `$${cost.toFixed(4)}`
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
    'INFO': 'text-blue-400',
    'WARNING': 'text-yellow-400',
    'ERROR': 'text-red-400',
  }
  return colors[level] || 'text-gray-400'
}

function exportJSON() {
  const dataStr = JSON.stringify(props.traceData, null, 2)
  const dataBlob = new Blob([dataStr], { type: 'application/json' })
  const url = URL.createObjectURL(dataBlob)
  const link = document.createElement('a')
  link.href = url
  link.download = `trace-${props.traceId}.json`
  link.click()
  URL.revokeObjectURL(url)
}

function copyURL() {
  const url = `${window.location.origin}/trace/${props.traceId}`
  navigator.clipboard.writeText(url)
}
</script>

<style scoped>
.trace-panel {
  display: flex;
  flex-direction: column;
  height: 100%;
  overflow: hidden;
}

.panel-header {
  padding: 16px 20px;
  background: #0d1117;
  border-bottom: 1px solid #1c2128;
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.trace-info {
  flex: 1;
}

.trace-title {
  font-size: 16px;
  font-weight: 600;
  color: #c7cdd8;
  margin: 0 0 8px 0;
  display: flex;
  align-items: center;
  gap: 8px;
}

.compare-num {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  background: #ffa500;
  color: #0a0e14;
  border-radius: 50%;
  font-size: 12px;
  font-weight: 700;
}

.trace-stats {
  display: flex;
  align-items: center;
  gap: 12px;
  font-size: 12px;
}

.stat {
  color: #8b949e;
  font-family: 'Fira Code', monospace;
}

.stat.cost {
  color: #ffa500;
}

.stat.error {
  color: #ff6b6b;
  font-weight: 600;
}

.panel-actions {
  display: flex;
  gap: 4px;
}

.action-btn {
  padding: 8px;
  background: #161b22;
  border: 1px solid #1c2128;
  border-radius: 4px;
  color: #8b949e;
  cursor: pointer;
  transition: all 0.15s ease;
}

.action-btn:hover {
  background: #1c2128;
  border-color: #30363d;
  color: #c7cdd8;
}

.panel-content {
  flex: 1;
  overflow-y: auto;
  padding: 20px;
}

.section {
  margin-bottom: 24px;
}

.section-title {
  font-size: 13px;
  font-weight: 600;
  color: #00d4aa;
  margin: 0 0 12px 0;
  text-transform: lowercase;
  letter-spacing: 0.5px;
}

/* Stats Summary Card */
.stats-card {
  background: #161b22;
  border: 1px solid #1c2128;
  border-radius: 6px;
  padding: 20px;
  margin-bottom: 24px;
}

.stat-group {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(120px, 1fr));
  gap: 20px;
}

.stat-item {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.stat-label {
  font-size: 11px;
  color: #8b949e;
  text-transform: uppercase;
  letter-spacing: 0.5px;
  font-weight: 600;
}

.stat-value {
  font-size: 24px;
  font-weight: 700;
  color: #c7cdd8;
  font-family: 'Fira Code', monospace;
  line-height: 1;
}

.stat-value.primary {
  color: #00d4aa;
}

.stat-value.cost {
  color: #ffa500;
}

.stat-value.error {
  color: #ff6b6b;
}

.metadata-grid {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.metadata-row {
  display: flex;
  align-items: flex-start;
  gap: 16px;
  padding: 8px 12px;
  background: #161b22;
  border: 1px solid #1c2128;
  border-radius: 4px;
}

.label {
  min-width: 100px;
  color: #8b949e;
  font-size: 12px;
  font-weight: 500;
}

.value {
  flex: 1;
  color: #c7cdd8;
  font-size: 12px;
}

.value.mono {
  font-family: 'Fira Code', monospace;
  color: #00d4aa;
}

.value.env {
  color: #ffa500;
  font-weight: 600;
}

.value.tags {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.tag {
  padding: 2px 8px;
  background: #1c2128;
  border: 1px solid #30363d;
  border-radius: 3px;
  color: #8b949e;
  font-size: 11px;
  font-family: 'Fira Code', monospace;
}

.empty {
  padding: 20px;
  text-align: center;
  color: #484f58;
  font-size: 12px;
}

.observations-tree {
  background: #0d1117;
  border: 1px solid #1c2128;
  border-radius: 4px;
  padding: 8px;
}
</style>

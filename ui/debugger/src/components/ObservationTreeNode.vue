<template>
  <div class="observation-node">
    <div
      :class="['observation-header', { 'has-error': node.level === 'ERROR', 'has-warning': node.level === 'WARNING' }]"
      :style="{ paddingLeft: `${node.depth * 1.5}rem` }"
      @click="toggleExpanded"
    >
      <!-- Expand/Collapse icon -->
      <span v-if="node.children.length > 0" class="expand-icon">
        {{ expanded ? '▼' : '▶' }}
      </span>
      <span v-else class="expand-icon-spacer"></span>

      <!-- Type badge -->
      <span :class="['type-badge', getObservationTypeColor(node.observation_type)]">
        {{ node.observation_type }}
      </span>

      <!-- Name -->
      <span class="observation-name">
        {{ node.name || node.id.substring(0, 8) }}
      </span>

      <!-- Duration -->
      <span class="observation-duration">
        {{ formatDuration(node.duration) }}
      </span>

      <!-- Cost (if available) -->
      <span v-if="node.total_cost" class="observation-cost">
        {{ formatCost(node.total_cost) }}
      </span>

      <!-- Level indicator -->
      <span :class="['level-indicator', getLevelColor(node.level)]">
        <svg v-if="node.level === 'ERROR'" fill="none" stroke="currentColor" viewBox="0 0 24 24" class="status-icon error">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 8v4m0 4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z"></path>
        </svg>
        <svg v-else-if="node.level === 'WARNING'" fill="none" stroke="currentColor" viewBox="0 0 24 24" class="status-icon warning">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z"></path>
        </svg>
        {{ node.level }}
      </span>
    </div>

    <!-- Expanded details -->
    <div v-if="expanded" class="observation-details" :style="{ paddingLeft: `${(node.depth + 1) * 1.5}rem` }">
      <div class="detail-row">
        <span class="detail-label">ID:</span>
        <span class="detail-value font-mono">{{ node.id }}</span>
      </div>

      <div v-if="node.model" class="detail-row">
        <span class="detail-label">Model:</span>
        <span class="detail-value">{{ node.model }}</span>
      </div>

      <div v-if="node.latency" class="detail-row">
        <span class="detail-label">Latency:</span>
        <span class="detail-value">{{ formatDuration(node.latency) }}</span>
      </div>

      <div v-if="node.time_to_first_token && node.latency" class="detail-row full-width">
        <TTFTMetrics
          :ttft="node.time_to_first_token"
          :latency="node.latency"
          :output-tokens="node.output_usage"
        />
      </div>

      <div v-if="node.total_usage > 0" class="detail-row full-width">
        <TokenUsageBreakdown
          :input="node.input_usage"
          :output="node.output_usage"
          :totalCost="node.total_cost || 0"
        />
      </div>

      <div v-if="node.input_cost || node.output_cost" class="detail-row full-width">
        <CostBreakdown
          :inputCost="node.input_cost || 0"
          :outputCost="node.output_cost || 0"
          :inputTokens="node.input_usage"
          :outputTokens="node.output_usage"
        />
      </div>

      <div v-if="node.level === 'ERROR' || node.level === 'WARNING'" class="detail-row full-width">
        <ErrorDisplay
          :level="node.level.toLowerCase() as 'error' | 'warning'"
          :message="node.status_message ?? undefined"
          :data="node.output"
        />
      </div>

      <div v-else-if="node.status_message" class="detail-row">
        <span class="detail-label">Status:</span>
        <span class="detail-value">{{ node.status_message }}</span>
      </div>

      <div v-if="node.input" class="detail-row full-width">
        <JsonViewer :data="node.input" label="Input" :collapsible="true" />
      </div>

      <div v-if="node.output && node.level !== 'ERROR' && node.level !== 'WARNING'" class="detail-row full-width">
        <JsonViewer :data="node.output" label="Output" :collapsible="true" />
      </div>
    </div>

    <!-- Children nodes -->
    <div v-if="expanded && node.children.length > 0" class="children">
      <ObservationTreeNode
        v-for="child in node.children"
        :key="child.id"
        :node="child"
        :expandedState="props.expandedState"
        :formatDuration="props.formatDuration"
        :formatCost="props.formatCost"
        :getObservationTypeColor="props.getObservationTypeColor"
        :getLevelColor="props.getLevelColor"
      />
    </div>
  </div>
</template>

<script lang="ts">
export default {
  name: 'ObservationTreeNode'
}
</script>

<script setup lang="ts">
import { computed } from 'vue'
import type { ObservationTreeNode as TreeNode } from '../composables/useTraceDetail'
import JsonViewer from './JsonViewer.vue'
import TokenUsageBreakdown from './TokenUsageBreakdown.vue'
import CostBreakdown from './CostBreakdown.vue'
import ErrorDisplay from './ErrorDisplay.vue'
import TTFTMetrics from './TTFTMetrics.vue'

interface Props {
  node: TreeNode
  expandedState?: Record<string, boolean>
  formatDuration: (ms: number | undefined) => string
  formatCost: (cost: number | null | undefined) => string
  getObservationTypeColor: (type: string) => string
  getLevelColor: (level: string) => string
}

const props = defineProps<Props>()

const expanded = computed({
  get: () => props.expandedState?.[props.node.id] ?? false,
  set: (value: boolean) => {
    if (props.expandedState) {
      props.expandedState[props.node.id] = value
    }
  }
})

function toggleExpanded() {
  expanded.value = !expanded.value
}
</script>

<style scoped>
.observation-node {
  border-left: 2px solid #334155;
}

.observation-header {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  padding: 0.75rem;
  cursor: pointer;
  transition: background-color 0.2s;
  border-radius: 0.375rem;
}

.observation-header:hover {
  background-color: #2d3748;
}

.observation-header.has-error {
  background-color: #7f1d1d;
  border: 1px solid #991b1b;
  border-radius: 0.375rem;
}

.observation-header.has-error:hover {
  background-color: #991b1b;
}

.observation-header.has-warning {
  background-color: #78350f;
  border: 1px solid #92400e;
  border-radius: 0.375rem;
}

.observation-header.has-warning:hover {
  background-color: #92400e;
}

.expand-icon {
  font-size: 0.75rem;
  color: #94a3b8;
  width: 1rem;
  text-align: center;
}

.expand-icon-spacer {
  width: 1rem;
}

.type-badge {
  padding: 0.25rem 0.5rem;
  border-radius: 0.25rem;
  font-size: 0.75rem;
  font-weight: 600;
  color: white;
  text-transform: uppercase;
}

.bg-blue-500 { background-color: #3b82f6; }
.bg-green-500 { background-color: #10b981; }
.bg-purple-500 { background-color: #a855f7; }
.bg-orange-500 { background-color: #f97316; }
.bg-yellow-500 { background-color: #eab308; }
.bg-pink-500 { background-color: #ec4899; }
.bg-cyan-500 { background-color: #06b6d4; }
.bg-red-500 { background-color: #ef4444; }
.bg-indigo-500 { background-color: #6366f1; }
.bg-gray-500 { background-color: #6b7280; }
.bg-gray-400 { background-color: #9ca3af; }

.observation-name {
  flex: 1;
  color: #cbd5e1;
  font-weight: 500;
}

.observation-duration {
  color: #94a3b8;
  font-size: 0.875rem;
  font-family: monospace;
}

.observation-cost {
  color: #fbbf24;
  font-size: 0.875rem;
  font-family: monospace;
}

.level-indicator {
  display: flex;
  align-items: center;
  gap: 0.375rem;
  font-size: 0.75rem;
  font-weight: 500;
  text-transform: uppercase;
}

.status-icon {
  width: 1rem;
  height: 1rem;
  flex-shrink: 0;
}

.status-icon.error {
  color: #fca5a5;
}

.status-icon.warning {
  color: #fbbf24;
}

.text-gray-400 { color: #9ca3af; }
.text-blue-400 { color: #60a5fa; }
.text-yellow-400 { color: #fbbf24; }
.text-red-400 { color: #f87171; }

.observation-details {
  padding: 1rem;
  background-color: #1a202c;
  border-radius: 0.375rem;
  margin: 0.5rem 1rem;
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
}

.detail-row {
  display: grid;
  grid-template-columns: 150px 1fr;
  gap: 1rem;
  align-items: start;
}

.detail-row.full-width {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
}

.detail-label {
  color: #94a3b8;
  font-size: 0.875rem;
  font-weight: 500;
}

.detail-value {
  color: #cbd5e1;
  font-size: 0.875rem;
}

.font-mono {
  font-family: monospace;
}

.children {
  margin-top: 0.25rem;
}
</style>

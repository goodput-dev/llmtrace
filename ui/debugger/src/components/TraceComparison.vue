<template>
  <div class="trace-comparison">
    <div class="comparison-header">
      <h3 class="comparison-title">Trace Comparison</h3>
      <button @click="$emit('close')" class="close-button">
        <svg class="icon" fill="none" stroke="currentColor" viewBox="0 0 24 24">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12"></path>
        </svg>
      </button>
    </div>

    <div class="comparison-grid">
      <!-- Left Trace -->
      <div class="trace-column">
        <div class="column-header">
          <h4 class="column-title">Trace A</h4>
          <span class="trace-id">{{ traceA.id.substring(0, 8) }}</span>
        </div>
        <div class="trace-info">
          <div class="info-row">
            <span class="info-label">Name:</span>
            <span class="info-value">{{ traceA.name || 'N/A' }}</span>
          </div>
          <div class="info-row">
            <span class="info-label">Created:</span>
            <span class="info-value">{{ formatTimestamp(traceA.created_at) }}</span>
          </div>
          <div class="info-row">
            <span class="info-label">Environment:</span>
            <span :class="['env-badge', traceA.environment]">{{ traceA.environment || 'N/A' }}</span>
          </div>
          <div class="info-row">
            <span class="info-label">User ID:</span>
            <span class="info-value">{{ formatUserId(traceA.user_id) }}</span>
          </div>
        </div>

        <div class="data-section">
          <h5 class="section-title">Input</h5>
          <JsonViewer :data="traceA.input" label="" :collapsible="true" />
        </div>

        <div class="data-section">
          <h5 class="section-title">Output</h5>
          <JsonViewer :data="traceA.output" label="" :collapsible="true" />
        </div>

        <div v-if="traceA.metadata" class="data-section">
          <h5 class="section-title">Metadata</h5>
          <JsonViewer :data="traceA.metadata" label="" :collapsible="true" />
        </div>
      </div>

      <!-- Divider -->
      <div class="divider"></div>

      <!-- Right Trace -->
      <div class="trace-column">
        <div class="column-header">
          <h4 class="column-title">Trace B</h4>
          <span class="trace-id">{{ traceB.id.substring(0, 8) }}</span>
        </div>
        <div class="trace-info">
          <div class="info-row">
            <span class="info-label">Name:</span>
            <span class="info-value">{{ traceB.name || 'N/A' }}</span>
          </div>
          <div class="info-row">
            <span class="info-label">Created:</span>
            <span class="info-value">{{ formatTimestamp(traceB.created_at) }}</span>
          </div>
          <div class="info-row">
            <span class="info-label">Environment:</span>
            <span :class="['env-badge', traceB.environment]">{{ traceB.environment || 'N/A' }}</span>
          </div>
          <div class="info-row">
            <span class="info-label">User ID:</span>
            <span class="info-value">{{ formatUserId(traceB.user_id) }}</span>
          </div>
        </div>

        <div class="data-section">
          <h5 class="section-title">Input</h5>
          <JsonViewer :data="traceB.input" label="" :collapsible="true" />
        </div>

        <div class="data-section">
          <h5 class="section-title">Output</h5>
          <JsonViewer :data="traceB.output" label="" :collapsible="true" />
        </div>

        <div v-if="traceB.metadata" class="data-section">
          <h5 class="section-title">Metadata</h5>
          <JsonViewer :data="traceB.metadata" label="" :collapsible="true" />
        </div>
      </div>
    </div>

    <!-- Differences Summary -->
    <div v-if="differences.length > 0" class="differences-section">
      <h4 class="differences-title">Key Differences</h4>
      <div class="differences-list">
        <div v-for="(diff, index) in differences" :key="index" class="difference-item">
          <span class="diff-icon">•</span>
          <span class="diff-field">{{ diff.field }}:</span>
          <span class="diff-description">{{ diff.description }}</span>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue'
import type { Trace } from '@/types/trace'
import JsonViewer from './JsonViewer.vue'
import { formatTimestamp, formatUserId } from '@/utils/formatters'

interface Props {
  traceA: Trace
  traceB: Trace
}

const props = defineProps<Props>()

defineEmits<{
  close: []
}>()

const differences = computed(() => {
  const diffs: Array<{ field: string; description: string }> = []

  // Compare names
  if (props.traceA.name !== props.traceB.name) {
    diffs.push({
      field: 'Name',
      description: `"${props.traceA.name || 'N/A'}" vs "${props.traceB.name || 'N/A'}"`
    })
  }

  // Compare environments
  if (props.traceA.environment !== props.traceB.environment) {
    diffs.push({
      field: 'Environment',
      description: `${props.traceA.environment || 'N/A'} vs ${props.traceB.environment || 'N/A'}`
    })
  }

  // Compare user IDs
  if (props.traceA.user_id !== props.traceB.user_id) {
    diffs.push({
      field: 'User ID',
      description: `Different users`
    })
  }

  // Compare input structure (simple comparison)
  const inputAStr = JSON.stringify(props.traceA.input)
  const inputBStr = JSON.stringify(props.traceB.input)
  if (inputAStr !== inputBStr) {
    diffs.push({
      field: 'Input',
      description: `Input data differs (${inputAStr.length} vs ${inputBStr.length} chars)`
    })
  }

  // Compare output structure
  const outputAStr = JSON.stringify(props.traceA.output)
  const outputBStr = JSON.stringify(props.traceB.output)
  if (outputAStr !== outputBStr) {
    diffs.push({
      field: 'Output',
      description: `Output data differs (${outputAStr.length} vs ${outputBStr.length} chars)`
    })
  }

  // Compare tags
  const tagsA = (props.traceA.tags || []).sort().join(',')
  const tagsB = (props.traceB.tags || []).sort().join(',')
  if (tagsA !== tagsB) {
    diffs.push({
      field: 'Tags',
      description: `Different tags applied`
    })
  }

  return diffs
})
</script>

<style scoped>
.trace-comparison {
  background: #0f1419;
  border-radius: 0.5rem;
  border: 1px solid #334155;
  overflow: hidden;
}

.comparison-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 1rem 1.5rem;
  background: #1a1f2e;
  border-bottom: 1px solid #334155;
}

.comparison-title {
  font-size: 1.25rem;
  font-weight: 600;
  color: #e2e8f0;
  margin: 0;
}

.close-button {
  padding: 0.5rem;
  background: transparent;
  border: none;
  color: #94a3b8;
  cursor: pointer;
  border-radius: 0.25rem;
  transition: all 0.2s;
}

.close-button:hover {
  background: #334155;
  color: #e2e8f0;
}

.icon {
  width: 1.25rem;
  height: 1.25rem;
}

.comparison-grid {
  display: grid;
  grid-template-columns: 1fr auto 1fr;
  gap: 1.5rem;
  padding: 1.5rem;
  max-height: 70vh;
  overflow-y: auto;
}

.trace-column {
  display: flex;
  flex-direction: column;
  gap: 1rem;
}

.column-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding-bottom: 0.75rem;
  border-bottom: 2px solid #3b82f6;
}

.column-title {
  font-size: 1rem;
  font-weight: 600;
  color: #e2e8f0;
  margin: 0;
}

.trace-id {
  font-size: 0.75rem;
  color: #64748b;
  font-family: 'Monaco', 'Menlo', 'Ubuntu Mono', 'Consolas', 'source-code-pro', monospace;
}

.trace-info {
  background: #1a1f2e;
  border-radius: 0.375rem;
  padding: 1rem;
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
}

.info-row {
  display: flex;
  gap: 0.5rem;
}

.info-label {
  font-size: 0.875rem;
  color: #94a3b8;
  min-width: 6rem;
  font-weight: 500;
}

.info-value {
  font-size: 0.875rem;
  color: #e2e8f0;
}

.env-badge {
  padding: 0.125rem 0.5rem;
  border-radius: 0.25rem;
  font-size: 0.75rem;
  font-weight: 600;
  text-transform: uppercase;
}

.env-badge.production {
  background: #dc2626;
  color: white;
}

.env-badge.staging {
  background: #f59e0b;
  color: white;
}

.env-badge.development {
  background: #10b981;
  color: white;
}

.divider {
  width: 1px;
  background: #334155;
}

.data-section {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
}

.section-title {
  font-size: 0.875rem;
  font-weight: 600;
  color: #94a3b8;
  text-transform: uppercase;
  letter-spacing: 0.05em;
  margin: 0;
}

.differences-section {
  padding: 1.5rem;
  background: #1a1f2e;
  border-top: 1px solid #334155;
}

.differences-title {
  font-size: 1rem;
  font-weight: 600;
  color: #e2e8f0;
  margin: 0 0 1rem 0;
}

.differences-list {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
}

.difference-item {
  display: flex;
  gap: 0.5rem;
  font-size: 0.875rem;
  color: #cbd5e1;
  padding: 0.5rem;
  background: #0f172a;
  border-radius: 0.25rem;
  border-left: 3px solid #f59e0b;
}

.diff-icon {
  color: #f59e0b;
  font-weight: bold;
}

.diff-field {
  font-weight: 600;
  color: #60a5fa;
  min-width: 6rem;
}

.diff-description {
  color: #94a3b8;
}
</style>

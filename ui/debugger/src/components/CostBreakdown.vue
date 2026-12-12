<template>
  <div class="cost-breakdown">
    <div class="cost-header">
      <span class="cost-label">Cost Analysis</span>
      <span class="cost-total">{{ formatCost(totalCost) }}</span>
    </div>

    <!-- Visual bar breakdown -->
    <div v-if="inputCost > 0 || outputCost > 0" class="cost-bar">
      <div
        v-if="inputCost > 0"
        class="cost-segment input"
        :style="{ width: inputPercent + '%' }"
        :title="`Input: ${formatCost(inputCost)} (${inputPercent.toFixed(1)}%)`"
      >
        <span v-if="inputPercent > 15" class="segment-label">{{ formatCost(inputCost) }}</span>
      </div>
      <div
        v-if="outputCost > 0"
        class="cost-segment output"
        :style="{ width: outputPercent + '%' }"
        :title="`Output: ${formatCost(outputCost)} (${outputPercent.toFixed(1)}%)`"
      >
        <span v-if="outputPercent > 15" class="segment-label">{{ formatCost(outputCost) }}</span>
      </div>
    </div>

    <!-- Detailed breakdown -->
    <div class="cost-details">
      <div v-if="inputCost > 0" class="cost-detail-item">
        <span class="cost-detail-dot input"></span>
        <span class="cost-detail-label">Input Cost</span>
        <span class="cost-detail-value">{{ formatCost(inputCost) }}</span>
        <span class="cost-detail-percent">({{ inputPercent.toFixed(1) }}%)</span>
      </div>
      <div v-if="outputCost > 0" class="cost-detail-item">
        <span class="cost-detail-dot output"></span>
        <span class="cost-detail-label">Output Cost</span>
        <span class="cost-detail-value">{{ formatCost(outputCost) }}</span>
        <span class="cost-detail-percent">({{ outputPercent.toFixed(1) }}%)</span>
      </div>

      <!-- Additional metrics -->
      <div v-if="inputTokens > 0 || outputTokens > 0" class="cost-metrics">
        <div v-if="inputTokens > 0" class="cost-metric">
          <span class="metric-label">Input rate:</span>
          <span class="metric-value">{{ formatCost(inputCostPerToken) }}/token</span>
        </div>
        <div v-if="outputTokens > 0" class="cost-metric">
          <span class="metric-label">Output rate:</span>
          <span class="metric-value">{{ formatCost(outputCostPerToken) }}/token</span>
        </div>
        <div v-if="totalTokens > 0" class="cost-metric">
          <span class="metric-label">Avg rate:</span>
          <span class="metric-value">{{ formatCost(avgCostPerToken) }}/token</span>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue'
import { formatCost } from '@/utils/formatters'

interface Props {
  inputCost: number
  outputCost: number
  inputTokens?: number
  outputTokens?: number
}

const props = withDefaults(defineProps<Props>(), {
  inputTokens: 0,
  outputTokens: 0
})

const totalCost = computed(() => props.inputCost + props.outputCost)
const totalTokens = computed(() => props.inputTokens + props.outputTokens)

const inputPercent = computed(() => {
  if (totalCost.value === 0) return 0
  return (props.inputCost / totalCost.value) * 100
})

const outputPercent = computed(() => {
  if (totalCost.value === 0) return 0
  return (props.outputCost / totalCost.value) * 100
})

const inputCostPerToken = computed(() => {
  if (props.inputTokens === 0) return 0
  return props.inputCost / props.inputTokens
})

const outputCostPerToken = computed(() => {
  if (props.outputTokens === 0) return 0
  return props.outputCost / props.outputTokens
})

const avgCostPerToken = computed(() => {
  if (totalTokens.value === 0) return 0
  return totalCost.value / totalTokens.value
})
</script>

<style scoped>
.cost-breakdown {
  background: #0f172a;
  border-radius: 0.375rem;
  padding: 0.75rem;
  border: 1px solid #334155;
}

.cost-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 0.5rem;
}

.cost-label {
  font-size: 0.75rem;
  color: #94a3b8;
  text-transform: uppercase;
  letter-spacing: 0.05em;
  font-weight: 600;
}

.cost-total {
  font-size: 0.875rem;
  color: #fbbf24;
  font-weight: 700;
}

.cost-bar {
  display: flex;
  height: 2rem;
  border-radius: 0.25rem;
  overflow: hidden;
  background: #1e293b;
  margin-bottom: 0.75rem;
}

.cost-segment {
  display: flex;
  align-items: center;
  justify-content: center;
  transition: all 0.3s ease;
  position: relative;
}

.cost-segment:hover {
  filter: brightness(1.2);
}

.cost-segment.input {
  background: linear-gradient(135deg, #8b5cf6 0%, #7c3aed 100%);
}

.cost-segment.output {
  background: linear-gradient(135deg, #f59e0b 0%, #d97706 100%);
}

.segment-label {
  font-size: 0.75rem;
  color: white;
  font-weight: 600;
  text-shadow: 0 1px 2px rgba(0, 0, 0, 0.3);
}

.cost-details {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
}

.cost-detail-item {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  font-size: 0.875rem;
}

.cost-detail-dot {
  width: 0.75rem;
  height: 0.75rem;
  border-radius: 50%;
}

.cost-detail-dot.input {
  background: #8b5cf6;
}

.cost-detail-dot.output {
  background: #f59e0b;
}

.cost-detail-label {
  color: #94a3b8;
  min-width: 6rem;
}

.cost-detail-value {
  color: #e2e8f0;
  font-weight: 600;
  font-family: 'Monaco', 'Menlo', 'Ubuntu Mono', 'Consolas', 'source-code-pro', monospace;
}

.cost-detail-percent {
  color: #64748b;
  font-size: 0.8125rem;
  margin-left: auto;
}

.cost-metrics {
  margin-top: 0.5rem;
  padding-top: 0.5rem;
  border-top: 1px solid #334155;
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(120px, 1fr));
  gap: 0.5rem;
}

.cost-metric {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
}

.metric-label {
  font-size: 0.75rem;
  color: #64748b;
}

.metric-value {
  font-size: 0.8125rem;
  color: #fbbf24;
  font-weight: 600;
  font-family: 'Monaco', 'Menlo', 'Ubuntu Mono', 'Consolas', 'source-code-pro', monospace;
}
</style>

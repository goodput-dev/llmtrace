<template>
  <div class="token-usage">
    <div class="token-header">
      <span class="token-label">Token Usage</span>
      <span class="token-total">{{ formatTokens(total) }} total</span>
    </div>

    <!-- Visual bar breakdown -->
    <div class="token-bar">
      <div
        v-if="input > 0"
        class="token-segment input"
        :style="{ width: inputPercent + '%' }"
        :title="`Input: ${formatTokens(input)} (${inputPercent.toFixed(1)}%)`"
      >
        <span v-if="inputPercent > 15" class="segment-label">{{ formatTokens(input) }}</span>
      </div>
      <div
        v-if="output > 0"
        class="token-segment output"
        :style="{ width: outputPercent + '%' }"
        :title="`Output: ${formatTokens(output)} (${outputPercent.toFixed(1)}%)`"
      >
        <span v-if="outputPercent > 15" class="segment-label">{{ formatTokens(output) }}</span>
      </div>
    </div>

    <!-- Detailed breakdown -->
    <div class="token-details">
      <div class="token-detail-item">
        <span class="token-detail-dot input"></span>
        <span class="token-detail-label">Input</span>
        <span class="token-detail-value">{{ formatTokens(input) }}</span>
        <span class="token-detail-percent">({{ inputPercent.toFixed(1) }}%)</span>
      </div>
      <div class="token-detail-item">
        <span class="token-detail-dot output"></span>
        <span class="token-detail-label">Output</span>
        <span class="token-detail-value">{{ formatTokens(output) }}</span>
        <span class="token-detail-percent">({{ outputPercent.toFixed(1) }}%)</span>
      </div>
      <div v-if="costPerToken > 0" class="token-detail-item cost">
        <span class="token-detail-label">Avg Cost/Token</span>
        <span class="token-detail-value">{{ formatCost(costPerToken) }}</span>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue'
import { formatTokens, formatCost } from '@/utils/formatters'

interface Props {
  input: number
  output: number
  totalCost?: number
}

const props = withDefaults(defineProps<Props>(), {
  totalCost: 0
})

const total = computed(() => props.input + props.output)

const inputPercent = computed(() => {
  if (total.value === 0) return 0
  return (props.input / total.value) * 100
})

const outputPercent = computed(() => {
  if (total.value === 0) return 0
  return (props.output / total.value) * 100
})

const costPerToken = computed(() => {
  if (total.value === 0 || !props.totalCost) return 0
  return props.totalCost / total.value
})
</script>

<style scoped>
.token-usage {
  background: #0f172a;
  border-radius: 0.375rem;
  padding: 0.75rem;
  border: 1px solid #334155;
}

.token-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 0.5rem;
}

.token-label {
  font-size: 0.75rem;
  color: #94a3b8;
  text-transform: uppercase;
  letter-spacing: 0.05em;
  font-weight: 600;
}

.token-total {
  font-size: 0.875rem;
  color: #e2e8f0;
  font-weight: 600;
}

.token-bar {
  display: flex;
  height: 2rem;
  border-radius: 0.25rem;
  overflow: hidden;
  background: #1e293b;
  margin-bottom: 0.75rem;
}

.token-segment {
  display: flex;
  align-items: center;
  justify-content: center;
  transition: all 0.3s ease;
  position: relative;
}

.token-segment:hover {
  filter: brightness(1.2);
}

.token-segment.input {
  background: linear-gradient(135deg, #3b82f6 0%, #2563eb 100%);
}

.token-segment.output {
  background: linear-gradient(135deg, #10b981 0%, #059669 100%);
}

.segment-label {
  font-size: 0.75rem;
  color: white;
  font-weight: 600;
  text-shadow: 0 1px 2px rgba(0, 0, 0, 0.3);
}

.token-details {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
}

.token-detail-item {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  font-size: 0.875rem;
}

.token-detail-item.cost {
  margin-top: 0.25rem;
  padding-top: 0.5rem;
  border-top: 1px solid #334155;
}

.token-detail-dot {
  width: 0.75rem;
  height: 0.75rem;
  border-radius: 50%;
}

.token-detail-dot.input {
  background: #3b82f6;
}

.token-detail-dot.output {
  background: #10b981;
}

.token-detail-label {
  color: #94a3b8;
  min-width: 4rem;
}

.token-detail-value {
  color: #e2e8f0;
  font-weight: 600;
  font-family: 'Monaco', 'Menlo', 'Ubuntu Mono', 'Consolas', 'source-code-pro', monospace;
}

.token-detail-percent {
  color: #64748b;
  font-size: 0.8125rem;
  margin-left: auto;
}
</style>

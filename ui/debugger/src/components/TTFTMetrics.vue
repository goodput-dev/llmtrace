<template>
  <div class="ttft-metrics">
    <div class="metrics-header">
      <h5 class="metrics-title">Time to First Token</h5>
      <span class="ttft-value">{{ formatDuration(ttft) }}</span>
    </div>

    <!-- Visual indicator -->
    <div class="ttft-visual">
      <div class="timeline">
        <!-- Request start to TTFT -->
        <div
          class="timeline-segment ttft-segment"
          :style="{ width: ttftPercentage + '%' }"
          :title="`TTFT: ${formatDuration(ttft)}`"
        >
          <span class="segment-label">TTFT</span>
        </div>

        <!-- TTFT to completion -->
        <div
          class="timeline-segment completion-segment"
          :style="{ width: completionPercentage + '%' }"
          :title="`Completion: ${formatDuration(completionDuration)}`"
        >
          <span class="segment-label">Generation</span>
        </div>
      </div>

      <div class="timeline-labels">
        <span class="label-start">Request</span>
        <span class="label-ttft">First Token</span>
        <span class="label-end">Complete</span>
      </div>
    </div>

    <!-- Metrics breakdown -->
    <div class="metrics-breakdown">
      <div class="metric-item">
        <span class="metric-label">Time to First Token:</span>
        <span class="metric-value">{{ formatDuration(ttft) }}</span>
        <span class="metric-percent">({{ ttftPercentage.toFixed(0) }}% of total)</span>
      </div>

      <div class="metric-item">
        <span class="metric-label">Generation Time:</span>
        <span class="metric-value">{{ formatDuration(completionDuration) }}</span>
        <span class="metric-percent">({{ completionPercentage.toFixed(0) }}% of total)</span>
      </div>

      <div class="metric-item">
        <span class="metric-label">Total Latency:</span>
        <span class="metric-value">{{ formatDuration(totalLatency) }}</span>
      </div>

      <div v-if="tokensPerSecond > 0" class="metric-item">
        <span class="metric-label">Tokens/Second:</span>
        <span class="metric-value highlight">{{ tokensPerSecond.toFixed(1) }} tok/s</span>
      </div>
    </div>

    <!-- Performance insight -->
    <div v-if="performanceInsight" :class="['performance-insight', performanceInsight.type]">
      <svg v-if="performanceInsight.type === 'fast'" class="insight-icon" fill="none" stroke="currentColor" viewBox="0 0 24 24">
        <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M13 10V3L4 14h7v7l9-11h-7z"></path>
      </svg>
      <svg v-else-if="performanceInsight.type === 'slow'" class="insight-icon" fill="none" stroke="currentColor" viewBox="0 0 24 24">
        <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 8v4l3 3m6-3a9 9 0 11-18 0 9 9 0 0118 0z"></path>
      </svg>
      <span class="insight-text">{{ performanceInsight.message }}</span>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue'
import { formatDuration } from '@/utils/formatters'

interface Props {
  ttft: number // Time to first token in ms
  latency: number // Total latency in ms
  outputTokens?: number // Number of output tokens generated
}

const props = defineProps<Props>()

const totalLatency = computed(() => props.latency)
const completionDuration = computed(() => Math.max(0, props.latency - props.ttft))

const ttftPercentage = computed(() => {
  if (totalLatency.value === 0) return 0
  return (props.ttft / totalLatency.value) * 100
})

const completionPercentage = computed(() => {
  if (totalLatency.value === 0) return 0
  return (completionDuration.value / totalLatency.value) * 100
})

// Calculate tokens per second during generation
const tokensPerSecond = computed(() => {
  if (!props.outputTokens || completionDuration.value === 0) return 0
  return (props.outputTokens / completionDuration.value) * 1000
})

// Performance insights
const performanceInsight = computed(() => {
  // Fast TTFT: < 500ms
  if (props.ttft < 500) {
    return {
      type: 'fast',
      message: 'Excellent TTFT: Users received first token very quickly'
    }
  }

  // Slow TTFT: > 2000ms
  if (props.ttft > 2000) {
    return {
      type: 'slow',
      message: 'High TTFT: Consider optimizing model loading or prompt length'
    }
  }

  // TTFT is large portion of total latency
  if (ttftPercentage.value > 70) {
    return {
      type: 'slow',
      message: 'TTFT dominates latency: Most time spent before first token'
    }
  }

  return null
})
</script>

<style scoped>
.ttft-metrics {
  background: #1a1f2e;
  border-radius: 0.5rem;
  padding: 1rem;
  border: 1px solid #334155;
}

.metrics-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 1rem;
}

.metrics-title {
  font-size: 0.875rem;
  font-weight: 600;
  color: #94a3b8;
  text-transform: uppercase;
  letter-spacing: 0.05em;
  margin: 0;
}

.ttft-value {
  font-size: 1.25rem;
  font-weight: 700;
  color: #60a5fa;
  font-family: 'Monaco', 'Menlo', 'Ubuntu Mono', 'Consolas', monospace;
}

.ttft-visual {
  margin-bottom: 1rem;
}

.timeline {
  display: flex;
  height: 40px;
  background: #0f172a;
  border-radius: 0.375rem;
  overflow: hidden;
  margin-bottom: 0.5rem;
}

.timeline-segment {
  display: flex;
  align-items: center;
  justify-content: center;
  transition: all 0.3s ease;
  position: relative;
}

.ttft-segment {
  background: linear-gradient(90deg, #f59e0b 0%, #f97316 100%);
}

.completion-segment {
  background: linear-gradient(90deg, #3b82f6 0%, #60a5fa 100%);
}

.segment-label {
  font-size: 0.75rem;
  font-weight: 600;
  color: white;
  text-shadow: 0 1px 2px rgba(0, 0, 0, 0.3);
  white-space: nowrap;
}

.timeline-labels {
  display: flex;
  justify-content: space-between;
  font-size: 0.75rem;
  color: #64748b;
  padding: 0 0.25rem;
}

.label-start,
.label-ttft,
.label-end {
  white-space: nowrap;
}

.metrics-breakdown {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
  margin-bottom: 1rem;
  padding-top: 1rem;
  border-top: 1px solid #2d3748;
}

.metric-item {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  font-size: 0.875rem;
}

.metric-label {
  color: #94a3b8;
  min-width: 140px;
}

.metric-value {
  color: #cbd5e1;
  font-family: monospace;
  font-weight: 500;
}

.metric-value.highlight {
  color: #10b981;
  font-weight: 600;
}

.metric-percent {
  color: #64748b;
  font-size: 0.75rem;
}

.performance-insight {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.75rem;
  border-radius: 0.375rem;
  margin-top: 1rem;
}

.performance-insight.fast {
  background: rgba(16, 185, 129, 0.1);
  border: 1px solid #10b981;
}

.performance-insight.slow {
  background: rgba(245, 158, 11, 0.1);
  border: 1px solid #f59e0b;
}

.insight-icon {
  width: 1.25rem;
  height: 1.25rem;
  flex-shrink: 0;
}

.performance-insight.fast .insight-icon {
  color: #10b981;
}

.performance-insight.slow .insight-icon {
  color: #f59e0b;
}

.insight-text {
  font-size: 0.875rem;
  color: #cbd5e1;
  line-height: 1.5;
}
</style>

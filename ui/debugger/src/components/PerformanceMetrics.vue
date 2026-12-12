<template>
  <div class="performance-metrics">
    <div class="metrics-header">
      <h4 class="metrics-title">{{ title }}</h4>
      <span v-if="sampleSize" class="sample-size">{{ sampleSize }} samples</span>
    </div>

    <!-- Percentile Cards -->
    <div class="percentile-grid">
      <div class="percentile-card">
        <div class="percentile-label">p50 (Median)</div>
        <div class="percentile-value">{{ formatDuration(p50) }}</div>
        <div class="percentile-sublabel">50% of requests</div>
      </div>

      <div class="percentile-card">
        <div class="percentile-label">p95</div>
        <div class="percentile-value">{{ formatDuration(p95) }}</div>
        <div class="percentile-sublabel">95% of requests</div>
      </div>

      <div class="percentile-card">
        <div class="percentile-label">p99</div>
        <div class="percentile-value">{{ formatDuration(p99) }}</div>
        <div class="percentile-sublabel">99% of requests</div>
      </div>

      <div class="percentile-card highlight">
        <div class="percentile-label">Max</div>
        <div class="percentile-value">{{ formatDuration(max) }}</div>
        <div class="percentile-sublabel">Slowest request</div>
      </div>
    </div>

    <!-- Visual Distribution -->
    <div v-if="showDistribution" class="distribution-section">
      <h5 class="section-title">Latency Distribution</h5>
      <div class="distribution-bars">
        <div
          v-for="(bucket, index) in distributionBuckets"
          :key="index"
          class="distribution-bar-wrapper"
          :title="`${bucket.range}: ${bucket.count} traces (${bucket.percentage.toFixed(1)}%)`"
        >
          <div
            class="distribution-bar"
            :style="{ height: bucket.percentage + '%' }"
          >
            <span v-if="bucket.percentage > 10" class="bar-count">{{ bucket.count }}</span>
          </div>
          <div class="bar-label">{{ bucket.label }}</div>
        </div>
      </div>
    </div>

    <!-- Key Insights -->
    <div v-if="insights.length > 0" class="insights-section">
      <h5 class="section-title">Performance Insights</h5>
      <div class="insights-list">
        <div
          v-for="(insight, index) in insights"
          :key="index"
          :class="['insight-item', insight.type]"
        >
          <svg v-if="insight.type === 'warning'" class="insight-icon" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z"></path>
          </svg>
          <svg v-else-if="insight.type === 'success'" class="insight-icon" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 12l2 2 4-4m6 2a9 9 0 11-18 0 9 9 0 0118 0z"></path>
          </svg>
          <svg v-else class="insight-icon" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M13 16h-1v-4h-1m1-4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z"></path>
          </svg>
          <span class="insight-text">{{ insight.message }}</span>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue'
import { formatDuration as formatDurationUtil } from '@/utils/formatters'

interface Props {
  title?: string
  latencies: number[] // Array of latency values in milliseconds
  showDistribution?: boolean
}

const props = withDefaults(defineProps<Props>(), {
  title: 'Latency Performance',
  showDistribution: true
})

const sampleSize = computed(() => props.latencies.length)

// Calculate percentiles
const sortedLatencies = computed(() => {
  return [...props.latencies].sort((a, b) => a - b)
})

const p50 = computed(() => getPercentile(sortedLatencies.value, 50))
const p95 = computed(() => getPercentile(sortedLatencies.value, 95))
const p99 = computed(() => getPercentile(sortedLatencies.value, 99))
const max = computed(() => sortedLatencies.value[sortedLatencies.value.length - 1] || 0)
const avg = computed(() => {
  if (props.latencies.length === 0) return 0
  return props.latencies.reduce((sum, val) => sum + val, 0) / props.latencies.length
})

function getPercentile(sorted: number[], percentile: number): number {
  if (sorted.length === 0) return 0
  const index = Math.ceil((percentile / 100) * sorted.length) - 1
  return sorted[Math.max(0, index)]
}

// Distribution buckets
const distributionBuckets = computed(() => {
  if (props.latencies.length === 0) return []

  const maxVal = max.value
  const bucketCount = 8
  const bucketSize = maxVal / bucketCount

  const buckets = Array.from({ length: bucketCount }, (_, i) => {
    const rangeStart = i * bucketSize
    const rangeEnd = (i + 1) * bucketSize
    const count = props.latencies.filter(v => v >= rangeStart && v < rangeEnd).length

    return {
      range: `${formatDuration(rangeStart)}-${formatDuration(rangeEnd)}`,
      label: i === 0 ? formatDuration(rangeStart) : formatDuration(rangeEnd),
      count,
      percentage: (count / props.latencies.length) * 100
    }
  })

  return buckets
})

// Performance insights
const insights = computed(() => {
  const results: Array<{ type: 'success' | 'warning' | 'info'; message: string }> = []

  if (props.latencies.length === 0) return results

  // Check for slow tail latency
  if (p99.value > p50.value * 3) {
    results.push({
      type: 'warning',
      message: `High tail latency detected: p99 is ${(p99.value / p50.value).toFixed(1)}x slower than median`
    })
  }

  // Check for consistent performance
  if (p99.value < p50.value * 1.5) {
    results.push({
      type: 'success',
      message: 'Consistent performance: Low variance between median and p99'
    })
  }

  // Check for very slow requests
  if (max.value > 10000) {
    results.push({
      type: 'warning',
      message: `Slowest request took ${formatDuration(max.value)} - consider investigating`
    })
  }

  // Check average performance
  if (avg.value < 1000) {
    results.push({
      type: 'success',
      message: `Fast average response time: ${formatDuration(avg.value)}`
    })
  } else if (avg.value > 5000) {
    results.push({
      type: 'warning',
      message: `Slow average response time: ${formatDuration(avg.value)}`
    })
  }

  return results
})

function formatDuration(ms: number | undefined): string {
  return formatDurationUtil(ms)
}
</script>

<style scoped>
.performance-metrics {
  background: #0f172a;
  border-radius: 0.5rem;
  padding: 1.5rem;
  border: 1px solid #334155;
}

.metrics-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 1.5rem;
}

.metrics-title {
  font-size: 1.125rem;
  font-weight: 600;
  color: #e2e8f0;
  margin: 0;
}

.sample-size {
  font-size: 0.875rem;
  color: #94a3b8;
}

.percentile-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(140px, 1fr));
  gap: 1rem;
  margin-bottom: 2rem;
}

.percentile-card {
  background: #1e293b;
  border-radius: 0.5rem;
  padding: 1rem;
  border: 1px solid #334155;
  transition: all 0.2s;
}

.percentile-card:hover {
  border-color: #60a5fa;
  transform: translateY(-2px);
}

.percentile-card.highlight {
  border-color: #f59e0b;
  background: rgba(245, 158, 11, 0.05);
}

.percentile-label {
  font-size: 0.75rem;
  color: #94a3b8;
  text-transform: uppercase;
  font-weight: 600;
  letter-spacing: 0.05em;
  margin-bottom: 0.5rem;
}

.percentile-value {
  font-size: 1.5rem;
  font-weight: 700;
  color: #60a5fa;
  font-family: 'Monaco', 'Menlo', 'Ubuntu Mono', 'Consolas', monospace;
  margin-bottom: 0.25rem;
}

.percentile-card.highlight .percentile-value {
  color: #fbbf24;
}

.percentile-sublabel {
  font-size: 0.75rem;
  color: #64748b;
}

.distribution-section {
  margin-bottom: 2rem;
}

.section-title {
  font-size: 0.875rem;
  font-weight: 600;
  color: #94a3b8;
  text-transform: uppercase;
  letter-spacing: 0.05em;
  margin: 0 0 1rem 0;
}

.distribution-bars {
  display: flex;
  align-items: flex-end;
  justify-content: space-around;
  height: 150px;
  gap: 0.5rem;
  padding: 0 0.5rem;
  background: #1a1f2e;
  border-radius: 0.375rem;
  padding: 1rem;
}

.distribution-bar-wrapper {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  min-width: 0;
}

.distribution-bar {
  width: 100%;
  max-width: 50px;
  background: linear-gradient(180deg, #60a5fa 0%, #3b82f6 100%);
  border-radius: 0.25rem 0.25rem 0 0;
  transition: all 0.3s ease;
  display: flex;
  align-items: flex-start;
  justify-content: center;
  padding-top: 0.25rem;
  min-height: 2px;
}

.distribution-bar:hover {
  filter: brightness(1.2);
  transform: translateY(-2px);
}

.bar-count {
  font-size: 0.75rem;
  font-weight: 600;
  color: white;
  text-shadow: 0 1px 2px rgba(0, 0, 0, 0.3);
}

.bar-label {
  margin-top: 0.5rem;
  font-size: 0.7rem;
  color: #94a3b8;
  text-align: center;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 100%;
}

.insights-section {
  margin-top: 1.5rem;
}

.insights-list {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
}

.insight-item {
  display: flex;
  align-items: flex-start;
  gap: 0.75rem;
  padding: 0.75rem;
  background: #1e293b;
  border-radius: 0.375rem;
  border-left: 3px solid;
  transition: all 0.2s;
}

.insight-item:hover {
  background: #2d3748;
}

.insight-item.success {
  border-left-color: #10b981;
}

.insight-item.warning {
  border-left-color: #f59e0b;
}

.insight-item.info {
  border-left-color: #60a5fa;
}

.insight-icon {
  width: 1.25rem;
  height: 1.25rem;
  flex-shrink: 0;
  margin-top: 0.125rem;
}

.insight-item.success .insight-icon {
  color: #10b981;
}

.insight-item.warning .insight-icon {
  color: #f59e0b;
}

.insight-item.info .insight-icon {
  color: #60a5fa;
}

.insight-text {
  font-size: 0.875rem;
  color: #cbd5e1;
  line-height: 1.5;
}
</style>

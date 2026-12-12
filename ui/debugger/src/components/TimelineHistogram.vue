<template>
  <div class="timeline-histogram">
    <!-- Header with time range selector -->
    <div class="histogram-header">
      <h3 class="histogram-title">Timeline</h3>
      <div class="time-range-selector">
        <button
          v-for="range in timeRanges"
          :key="range.value"
          :class="['range-btn', { active: selectedRange === range.value }]"
          @click="selectRange(range.value)"
        >
          {{ range.label }}
        </button>
      </div>
      <button class="refresh-btn" @click="fetchData" :disabled="loading">
        {{ loading ? '...' : 'Refresh' }}
      </button>
    </div>

    <!-- Histogram chart -->
    <div class="histogram-chart" ref="chartRef">
      <div class="chart-container">
        <!-- Y-axis labels -->
        <div class="y-axis">
          <span class="y-label">{{ maxCount }}</span>
          <span class="y-label">{{ Math.floor(maxCount / 2) }}</span>
          <span class="y-label">0</span>
        </div>

        <!-- Bars -->
        <div class="bars-container">
          <div
            v-for="(bucket, index) in buckets"
            :key="index"
            class="bar-wrapper"
            :style="{ width: `${100 / buckets.length}%` }"
            @click="onBucketClick(bucket)"
            @mouseenter="showTooltip(bucket, $event)"
            @mouseleave="hideTooltip"
          >
            <div class="bar-stack">
              <!-- Error bar (stacked on top) -->
              <div
                v-if="bucket.error_count > 0"
                class="bar bar-error"
                :style="{ height: `${getBarHeight(bucket.error_count)}%` }"
              ></div>
              <!-- Normal bar -->
              <div
                class="bar bar-normal"
                :style="{
                  height: `${getBarHeight(bucket.count - bucket.error_count)}%`,
                  opacity: getOpacity(bucket)
                }"
              ></div>
            </div>
          </div>
        </div>

        <!-- X-axis labels -->
        <div class="x-axis">
          <span class="x-label">{{ formatTime(fromTime) }}</span>
          <span class="x-label">{{ formatTime(midTime) }}</span>
          <span class="x-label">{{ formatTime(toTime) }}</span>
        </div>
      </div>
    </div>

    <!-- Tooltip -->
    <div
      v-if="tooltipVisible"
      class="tooltip"
      :style="{ left: tooltipX + 'px', top: tooltipY + 'px' }"
    >
      <div class="tooltip-time">{{ tooltipData?.time }}</div>
      <div class="tooltip-stats">
        <span class="tooltip-stat">
          <span class="stat-label">Traces:</span>
          <span class="stat-value">{{ tooltipData?.count }}</span>
        </span>
        <span v-if="tooltipData?.error_count > 0" class="tooltip-stat error">
          <span class="stat-label">Errors:</span>
          <span class="stat-value">{{ tooltipData?.error_count }}</span>
        </span>
        <span v-if="tooltipData?.avg_latency" class="tooltip-stat">
          <span class="stat-label">Avg Latency:</span>
          <span class="stat-value">{{ tooltipData?.avg_latency?.toFixed(0) }}ms</span>
        </span>
        <span v-if="tooltipData?.total_cost" class="tooltip-stat">
          <span class="stat-label">Cost:</span>
          <span class="stat-value">${{ tooltipData?.total_cost?.toFixed(4) }}</span>
        </span>
      </div>
    </div>

    <!-- Summary stats -->
    <div class="histogram-footer">
      <div class="summary-stats">
        <span class="summary-stat">
          <span class="stat-label">Total:</span>
          <span class="stat-value">{{ totalTraces }}</span>
        </span>
        <span class="summary-stat">
          <span class="stat-label">Errors:</span>
          <span class="stat-value error">{{ totalErrors }}</span>
        </span>
        <span class="summary-stat">
          <span class="stat-label">Error Rate:</span>
          <span class="stat-value" :class="{ error: errorRate > 5 }">{{ errorRate.toFixed(1) }}%</span>
        </span>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, watch } from 'vue'

// Props
const props = defineProps<{
  environment?: string
  onTimeRangeClick?: (from: Date, to: Date) => void
}>()

// Emit events
const emit = defineEmits<{
  (e: 'bucketClick', from: Date, to: Date): void
}>()

// Time range options
const timeRanges = [
  { label: '15m', value: 15 },
  { label: '1h', value: 60 },
  { label: '6h', value: 360 },
  { label: '24h', value: 1440 },
]

// State
const selectedRange = ref(60) // Default to 1 hour
const buckets = ref<any[]>([])
const loading = ref(false)
const fromTime = ref<Date>(new Date())
const toTime = ref<Date>(new Date())

// Tooltip state
const tooltipVisible = ref(false)
const tooltipX = ref(0)
const tooltipY = ref(0)
const tooltipData = ref<any>(null)
const chartRef = ref<HTMLElement | null>(null)

// Computed
const maxCount = computed(() => {
  if (buckets.value.length === 0) return 10
  const max = Math.max(...buckets.value.map(b => b.count))
  return max > 0 ? max : 10
})

const midTime = computed(() => {
  return new Date((fromTime.value.getTime() + toTime.value.getTime()) / 2)
})

const totalTraces = computed(() => {
  return buckets.value.reduce((sum, b) => sum + b.count, 0)
})

const totalErrors = computed(() => {
  return buckets.value.reduce((sum, b) => sum + b.error_count, 0)
})

const errorRate = computed(() => {
  if (totalTraces.value === 0) return 0
  return (totalErrors.value / totalTraces.value) * 100
})

// Methods
async function fetchData() {
  loading.value = true

  const to = new Date()
  const from = new Date(to.getTime() - selectedRange.value * 60 * 1000)

  toTime.value = to
  fromTime.value = from

  try {
    const params = new URLSearchParams({
      from: from.toISOString(),
      to: to.toISOString(),
      buckets: '60'
    })

    if (props.environment) {
      params.append('environment', props.environment)
    }

    const response = await fetch(`/api/traces/histogram?${params}`)
    if (response.ok) {
      const data = await response.json()
      buckets.value = data.buckets || []
    } else {
      console.error('Failed to fetch histogram data:', response.statusText)
      buckets.value = []
    }
  } catch (error) {
    console.error('Error fetching histogram:', error)
    buckets.value = []
  } finally {
    loading.value = false
  }
}

function selectRange(range: number) {
  selectedRange.value = range
  fetchData()
}

function getBarHeight(count: number): number {
  if (maxCount.value === 0) return 0
  return (count / maxCount.value) * 100
}

function getOpacity(bucket: any): number {
  // Vary opacity based on latency or cost if available
  if (bucket.avg_latency && bucket.avg_latency > 1000) {
    return 1 // Highlight slow buckets
  }
  return 0.8
}

function formatTime(date: Date): string {
  const now = new Date()
  const isToday = date.toDateString() === now.toDateString()

  if (isToday) {
    return date.toLocaleTimeString('en-US', {
      hour: '2-digit',
      minute: '2-digit'
    })
  } else {
    return date.toLocaleDateString('en-US', {
      month: 'short',
      day: 'numeric',
      hour: '2-digit',
      minute: '2-digit'
    })
  }
}

function showTooltip(bucket: any, event: MouseEvent) {
  tooltipData.value = {
    time: new Date(bucket.timestamp).toLocaleTimeString('en-US', {
      hour: '2-digit',
      minute: '2-digit',
      second: '2-digit'
    }),
    count: bucket.count,
    error_count: bucket.error_count,
    avg_latency: bucket.avg_latency,
    total_cost: bucket.total_cost
  }

  const chartRect = chartRef.value?.getBoundingClientRect()
  if (chartRect) {
    tooltipX.value = event.clientX - chartRect.left
    tooltipY.value = event.clientY - chartRect.top - 80
  }

  tooltipVisible.value = true
}

function hideTooltip() {
  tooltipVisible.value = false
}

function onBucketClick(bucket: any) {
  // Calculate the time range for this bucket
  const bucketTime = new Date(bucket.timestamp)
  const bucketDuration = (toTime.value.getTime() - fromTime.value.getTime()) / buckets.value.length
  const bucketEnd = new Date(bucketTime.getTime() + bucketDuration)

  emit('bucketClick', bucketTime, bucketEnd)

  if (props.onTimeRangeClick) {
    props.onTimeRangeClick(bucketTime, bucketEnd)
  }
}

// Auto-refresh every 30 seconds when in live mode
let refreshInterval: number | null = null

onMounted(() => {
  fetchData()

  // Auto-refresh for short time ranges
  if (selectedRange.value <= 60) {
    refreshInterval = window.setInterval(fetchData, 30000)
  }
})

watch(selectedRange, (newRange) => {
  if (refreshInterval) {
    clearInterval(refreshInterval)
    refreshInterval = null
  }

  if (newRange <= 60) {
    refreshInterval = window.setInterval(fetchData, 30000)
  }
})
</script>

<style scoped>
.timeline-histogram {
  background: #111;
  border: 1px solid #222;
  border-radius: 0.5rem;
  padding: 1rem;
  margin-bottom: 1rem;
}

.histogram-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 1rem;
}

.histogram-title {
  font-size: 0.875rem;
  font-weight: 600;
  color: #e0e0e0;
  margin: 0;
}

.time-range-selector {
  display: flex;
  gap: 0.25rem;
}

.range-btn {
  padding: 0.25rem 0.75rem;
  background: #1a1a1a;
  border: 1px solid #333;
  border-radius: 0.25rem;
  color: #9ca3af;
  font-size: 0.75rem;
  cursor: pointer;
  transition: all 0.2s;
}

.range-btn:hover {
  background: #222;
  border-color: #444;
}

.range-btn.active {
  background: #3b82f6;
  border-color: #3b82f6;
  color: white;
}

.refresh-btn {
  padding: 0.25rem 0.75rem;
  background: #1a1a1a;
  border: 1px solid #333;
  border-radius: 0.25rem;
  color: #9ca3af;
  font-size: 0.75rem;
  cursor: pointer;
  transition: all 0.2s;
}

.refresh-btn:hover:not(:disabled) {
  background: #222;
  border-color: #444;
}

.refresh-btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.histogram-chart {
  position: relative;
  height: 120px;
}

.chart-container {
  display: flex;
  height: 100%;
}

.y-axis {
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  padding-right: 0.5rem;
  width: 40px;
}

.y-label {
  font-size: 0.625rem;
  color: #6b7280;
  text-align: right;
}

.bars-container {
  flex: 1;
  display: flex;
  align-items: flex-end;
  height: calc(100% - 20px);
  border-left: 1px solid #333;
  border-bottom: 1px solid #333;
}

.bar-wrapper {
  height: 100%;
  display: flex;
  align-items: flex-end;
  justify-content: center;
  padding: 0 1px;
  cursor: pointer;
}

.bar-wrapper:hover .bar {
  filter: brightness(1.2);
}

.bar-stack {
  width: 100%;
  display: flex;
  flex-direction: column;
  align-items: stretch;
}

.bar {
  width: 100%;
  min-height: 1px;
  transition: all 0.2s;
}

.bar-normal {
  background: linear-gradient(180deg, #3b82f6 0%, #1d4ed8 100%);
  border-radius: 2px 2px 0 0;
}

.bar-error {
  background: linear-gradient(180deg, #ef4444 0%, #b91c1c 100%);
  border-radius: 2px 2px 0 0;
}

.x-axis {
  position: absolute;
  bottom: 0;
  left: 40px;
  right: 0;
  display: flex;
  justify-content: space-between;
  padding-top: 0.25rem;
}

.x-label {
  font-size: 0.625rem;
  color: #6b7280;
}

.tooltip {
  position: absolute;
  background: #1f2937;
  border: 1px solid #374151;
  border-radius: 0.375rem;
  padding: 0.5rem 0.75rem;
  pointer-events: none;
  z-index: 100;
  box-shadow: 0 4px 6px rgba(0, 0, 0, 0.3);
  transform: translateX(-50%);
}

.tooltip-time {
  font-size: 0.75rem;
  color: #9ca3af;
  margin-bottom: 0.25rem;
}

.tooltip-stats {
  display: flex;
  flex-direction: column;
  gap: 0.125rem;
}

.tooltip-stat {
  font-size: 0.75rem;
  display: flex;
  justify-content: space-between;
  gap: 0.5rem;
}

.tooltip-stat .stat-label {
  color: #9ca3af;
}

.tooltip-stat .stat-value {
  color: #e0e0e0;
  font-weight: 500;
}

.tooltip-stat.error .stat-value {
  color: #ef4444;
}

.histogram-footer {
  margin-top: 0.75rem;
  padding-top: 0.75rem;
  border-top: 1px solid #222;
}

.summary-stats {
  display: flex;
  gap: 1.5rem;
}

.summary-stat {
  font-size: 0.75rem;
  display: flex;
  gap: 0.25rem;
}

.summary-stat .stat-label {
  color: #6b7280;
}

.summary-stat .stat-value {
  color: #e0e0e0;
  font-weight: 500;
}

.summary-stat .stat-value.error {
  color: #ef4444;
}
</style>

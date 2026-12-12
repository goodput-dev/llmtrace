<template>
  <div class="simple-bar-chart">
    <div class="chart-header">
      <h4 class="chart-title">{{ title }}</h4>
      <span v-if="total" class="chart-total">Total: {{ formatValue(total) }}</span>
    </div>

    <div class="chart-container">
      <div class="chart-bars">
        <div
          v-for="(item, index) in chartData"
          :key="index"
          class="bar-wrapper"
          :title="`${item.label}: ${formatValue(item.value)}`"
        >
          <div class="bar-container">
            <div
              class="bar"
              :class="barClass"
              :style="{ height: getBarHeight(item.value) + '%' }"
            >
              <span v-if="showValues && getBarHeight(item.value) > 15" class="bar-value">
                {{ formatValue(item.value) }}
              </span>
            </div>
          </div>
          <div class="bar-label">{{ item.label }}</div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue'

interface ChartDataItem {
  label: string
  value: number
}

interface Props {
  title: string
  data: ChartDataItem[]
  color?: 'blue' | 'green' | 'purple' | 'orange' | 'red'
  showValues?: boolean
  valueFormatter?: (value: number) => string
}

const props = withDefaults(defineProps<Props>(), {
  color: 'blue',
  showValues: true,
  valueFormatter: (value: number) => value.toString()
})

const chartData = computed(() => props.data)

const maxValue = computed(() => {
  if (chartData.value.length === 0) return 0
  return Math.max(...chartData.value.map(item => item.value))
})

const total = computed(() => {
  return chartData.value.reduce((sum, item) => sum + item.value, 0)
})

const barClass = computed(() => {
  return `bar--${props.color}`
})

function getBarHeight(value: number): number {
  if (maxValue.value === 0) return 0
  return (value / maxValue.value) * 100
}

function formatValue(value: number): string {
  return props.valueFormatter(value)
}
</script>

<style scoped>
.simple-bar-chart {
  background: #0f172a;
  border-radius: 0.5rem;
  padding: 1rem;
  border: 1px solid #334155;
}

.chart-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 1rem;
}

.chart-title {
  font-size: 1rem;
  font-weight: 600;
  color: #e2e8f0;
  margin: 0;
}

.chart-total {
  font-size: 0.875rem;
  color: #94a3b8;
  font-weight: 500;
}

.chart-container {
  min-height: 200px;
}

.chart-bars {
  display: flex;
  align-items: flex-end;
  justify-content: space-around;
  height: 200px;
  gap: 0.5rem;
  padding: 0 0.5rem;
}

.bar-wrapper {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  min-width: 0;
}

.bar-container {
  width: 100%;
  height: 180px;
  display: flex;
  align-items: flex-end;
  justify-content: center;
}

.bar {
  width: 100%;
  max-width: 60px;
  border-radius: 0.25rem 0.25rem 0 0;
  transition: all 0.3s ease;
  position: relative;
  display: flex;
  align-items: flex-start;
  justify-content: center;
  padding-top: 0.5rem;
  min-height: 2px;
}

.bar:hover {
  filter: brightness(1.2);
  transform: translateY(-2px);
}

.bar--blue {
  background: linear-gradient(180deg, #60a5fa 0%, #3b82f6 100%);
}

.bar--green {
  background: linear-gradient(180deg, #34d399 0%, #10b981 100%);
}

.bar--purple {
  background: linear-gradient(180deg, #a78bfa 0%, #8b5cf6 100%);
}

.bar--orange {
  background: linear-gradient(180deg, #fbbf24 0%, #f59e0b 100%);
}

.bar--red {
  background: linear-gradient(180deg, #f87171 0%, #dc2626 100%);
}

.bar-value {
  font-size: 0.75rem;
  font-weight: 600;
  color: white;
  text-shadow: 0 1px 2px rgba(0, 0, 0, 0.3);
}

.bar-label {
  margin-top: 0.5rem;
  font-size: 0.75rem;
  color: #94a3b8;
  text-align: center;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 100%;
}
</style>

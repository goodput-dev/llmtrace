<template>
  <div class="timing-waterfall">
    <h3 class="section-title">Performance Timeline</h3>

    <div v-if="observations.length === 0" class="empty-state">
      <p>No timing data available</p>
    </div>

    <div v-else class="waterfall-container">
      <!-- Timeline axis -->
      <div class="timeline-axis">
        <div v-for="mark in timelineMarks" :key="mark.value" class="time-mark" :style="{ left: mark.position + '%' }">
          <div class="time-label">{{ mark.label }}</div>
        </div>
      </div>

      <!-- Observation bars -->
      <div class="waterfall-bars">
        <div
          v-for="obs in sortedObservations"
          :key="obs.id"
          class="observation-bar-row"
          :title="`${obs.name || obs.id.substring(0, 8)}: ${formatDuration(obs.duration)}`"
        >
          <div class="observation-label">
            <span :class="['type-badge', getObservationTypeColor(obs.observation_type)]"></span>
            <span class="label-text">{{ obs.name || obs.id.substring(0, 8) }}</span>
          </div>
          <div class="bar-container">
            <div
              :class="['timing-bar', { 'has-error': obs.level === 'ERROR', 'has-warning': obs.level === 'WARNING' }]"
              :style="{
                left: getBarPosition(obs) + '%',
                width: getBarWidth(obs) + '%',
                backgroundColor: getTypeColor(obs.observation_type)
              }"
            >
              <span class="bar-label">{{ formatDuration(obs.duration) }}</span>
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue'
import type { Observation } from '../composables/useTraceDetail'

interface Props {
  observations: Observation[]
  formatDuration: (ms: number | undefined) => string
  getObservationTypeColor: (type: string) => string
}

const props = defineProps<Props>()

// Find the time range
const timeRange = computed(() => {
  if (props.observations.length === 0) {
    return { min: 0, max: 0, duration: 0 }
  }

  let minTime = Infinity
  let maxTime = 0

  props.observations.forEach(obs => {
    const startTime = new Date(obs.start_time).getTime()
    const endTime = obs.end_time ? new Date(obs.end_time).getTime() : startTime

    if (startTime < minTime) minTime = startTime
    if (endTime > maxTime) maxTime = endTime
  })

  return {
    min: minTime,
    max: maxTime,
    duration: maxTime - minTime
  }
})

// Sort observations by start time
const sortedObservations = computed(() => {
  return [...props.observations]
    .filter(obs => obs.end_time) // Only show completed observations
    .sort((a, b) => {
      const aStart = new Date(a.start_time).getTime()
      const bStart = new Date(b.start_time).getTime()
      return aStart - bStart
    })
    .map(obs => ({
      ...obs,
      duration: obs.end_time
        ? new Date(obs.end_time).getTime() - new Date(obs.start_time).getTime()
        : 0
    }))
})

// Generate timeline marks
const timelineMarks = computed(() => {
  if (timeRange.value.duration === 0) return []

  const marks = []
  const numMarks = 5

  for (let i = 0; i <= numMarks; i++) {
    const position = (i / numMarks) * 100
    const value = timeRange.value.min + (timeRange.value.duration * i / numMarks)
    const label = i === 0 ? '0ms' : props.formatDuration(value - timeRange.value.min)

    marks.push({ position, value, label })
  }

  return marks
})

// Calculate bar position (as percentage of total timeline)
function getBarPosition(obs: any): number {
  if (timeRange.value.duration === 0) return 0

  const startTime = new Date(obs.start_time).getTime()
  const offset = startTime - timeRange.value.min
  return (offset / timeRange.value.duration) * 100
}

// Calculate bar width (as percentage of total timeline)
function getBarWidth(obs: any): number {
  if (timeRange.value.duration === 0) return 0

  return Math.max(0.5, (obs.duration / timeRange.value.duration) * 100)
}

// Get color for observation type
function getTypeColor(type: string): string {
  const colors: Record<string, string> = {
    'SPAN': '#3b82f6',
    'GENERATION': '#10b981',
    'EVENT': '#a855f7',
    'AGENT': '#f97316',
    'TOOL': '#eab308',
    'CHAIN': '#ec4899',
    'RETRIEVER': '#06b6d4',
    'EVALUATOR': '#ef4444',
    'EMBEDDING': '#6366f1',
    'GUARDRAIL': '#6b7280',
  }
  return colors[type] || '#9ca3af'
}
</script>

<style scoped>
.timing-waterfall {
  background-color: #1e293b;
  border-radius: 0.75rem;
  padding: 1.5rem;
}

.section-title {
  font-size: 1.25rem;
  font-weight: 600;
  color: #cbd5e1;
  margin-bottom: 1.5rem;
}

.empty-state {
  padding: 3rem;
  text-align: center;
  color: #64748b;
}

.waterfall-container {
  position: relative;
}

.timeline-axis {
  position: relative;
  height: 2rem;
  border-bottom: 2px solid #334155;
  margin-bottom: 1rem;
}

.time-mark {
  position: absolute;
  top: 0;
  transform: translateX(-50%);
}

.time-mark::before {
  content: '';
  position: absolute;
  left: 50%;
  top: 0;
  width: 1px;
  height: 0.5rem;
  background-color: #475569;
}

.time-label {
  position: absolute;
  top: 0.75rem;
  left: 50%;
  transform: translateX(-50%);
  font-size: 0.75rem;
  color: #94a3b8;
  white-space: nowrap;
}

.waterfall-bars {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
}

.observation-bar-row {
  display: grid;
  grid-template-columns: 200px 1fr;
  gap: 1rem;
  align-items: center;
  min-height: 2rem;
}

.observation-label {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  overflow: hidden;
}

.type-badge {
  width: 0.5rem;
  height: 0.5rem;
  border-radius: 50%;
  flex-shrink: 0;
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

.label-text {
  font-size: 0.875rem;
  color: #cbd5e1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.bar-container {
  position: relative;
  height: 1.5rem;
  background-color: #0f172a;
  border-radius: 0.25rem;
  overflow: visible;
}

.timing-bar {
  position: absolute;
  height: 100%;
  border-radius: 0.25rem;
  display: flex;
  align-items: center;
  padding: 0 0.5rem;
  transition: opacity 0.2s;
  cursor: pointer;
  min-width: 2px;
}

.timing-bar:hover {
  opacity: 0.8;
}

.timing-bar.has-error {
  border: 2px solid #ef4444;
}

.timing-bar.has-warning {
  border: 2px solid #f59e0b;
}

.bar-label {
  font-size: 0.625rem;
  font-weight: 600;
  color: white;
  white-space: nowrap;
  text-shadow: 0 1px 2px rgba(0, 0, 0, 0.5);
}
</style>

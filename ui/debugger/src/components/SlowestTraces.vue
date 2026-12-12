<template>
  <div class="slowest-traces">
    <div class="traces-header">
      <h4 class="traces-title">{{ title }}</h4>
      <div class="header-controls">
        <select v-model="sortBy" class="sort-select">
          <option value="duration">Sort by Duration</option>
          <option value="cost">Sort by Cost</option>
          <option value="tokens">Sort by Tokens</option>
        </select>
        <select v-model.number="limit" class="limit-select">
          <option :value="10">Top 10</option>
          <option :value="25">Top 25</option>
          <option :value="50">Top 50</option>
        </select>
      </div>
    </div>

    <div v-if="sortedTraces.length === 0" class="empty-state">
      <p class="empty-text">No trace data available</p>
    </div>

    <div v-else class="traces-table-container">
      <table class="traces-table">
        <thead>
          <tr>
            <th class="th-rank">#</th>
            <th class="th-name">Trace Name</th>
            <th class="th-duration" @click="setSortBy('duration')">
              <div class="th-content">
                Duration
                <svg v-if="sortBy === 'duration'" class="sort-icon" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                  <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 9l-7 7-7-7"></path>
                </svg>
              </div>
            </th>
            <th class="th-cost" @click="setSortBy('cost')">
              <div class="th-content">
                Cost
                <svg v-if="sortBy === 'cost'" class="sort-icon" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                  <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 9l-7 7-7-7"></path>
                </svg>
              </div>
            </th>
            <th class="th-tokens" @click="setSortBy('tokens')">
              <div class="th-content">
                Tokens
                <svg v-if="sortBy === 'tokens'" class="sort-icon" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                  <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 9l-7 7-7-7"></path>
                </svg>
              </div>
            </th>
            <th class="th-timestamp">Created</th>
            <th class="th-action"></th>
          </tr>
        </thead>
        <tbody>
          <tr
            v-for="(trace, index) in sortedTraces"
            :key="trace.id"
            class="trace-row"
            @click="$emit('trace-click', trace)"
          >
            <td class="td-rank">{{ index + 1 }}</td>
            <td class="td-name">
              <div class="name-cell">
                <span class="trace-name">{{ trace.name || 'Unnamed' }}</span>
                <span class="trace-id">{{ trace.id.substring(0, 8) }}</span>
              </div>
            </td>
            <td class="td-duration">
              <div class="duration-cell">
                <div
                  class="duration-bar"
                  :style="{ width: getDurationBarWidth(trace.duration) + '%' }"
                  :class="getDurationClass(trace.duration)"
                ></div>
                <span class="duration-text">{{ formatDuration(trace.duration) }}</span>
              </div>
            </td>
            <td class="td-cost">
              <span class="cost-value">{{ formatCost(trace.total_cost) }}</span>
            </td>
            <td class="td-tokens">
              <span class="tokens-value">{{ formatTokens(trace.total_tokens) }}</span>
            </td>
            <td class="td-timestamp">
              <span class="timestamp-value">{{ formatTimestamp(trace.created_at) }}</span>
            </td>
            <td class="td-action">
              <button class="view-button" @click.stop="$emit('trace-click', trace)">
                View
              </button>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed } from 'vue'
import { formatDuration, formatCost, formatTokens, formatTimestamp } from '@/utils/formatters'
import type { Trace } from '@/types/trace'

interface Props {
  title?: string
  traces: Trace[]
  defaultLimit?: number
}

const props = withDefaults(defineProps<Props>(), {
  title: 'Slowest Traces',
  defaultLimit: 10
})

defineEmits<{
  'trace-click': [trace: Trace]
}>()

const sortBy = ref<'duration' | 'cost' | 'tokens'>('duration')
const limit = ref(props.defaultLimit)

const sortedTraces = computed(() => {
  const sorted = [...props.traces].sort((a, b) => {
    switch (sortBy.value) {
      case 'duration':
        return (b.duration || 0) - (a.duration || 0)
      case 'cost':
        return (b.total_cost || 0) - (a.total_cost || 0)
      case 'tokens':
        return (b.total_tokens || 0) - (a.total_tokens || 0)
      default:
        return 0
    }
  })

  return sorted.slice(0, limit.value)
})

const maxDuration = computed(() => {
  if (sortedTraces.value.length === 0) return 0
  return Math.max(...sortedTraces.value.map(t => t.duration || 0))
})

function setSortBy(newSortBy: 'duration' | 'cost' | 'tokens') {
  sortBy.value = newSortBy
}

function getDurationBarWidth(duration: number | undefined): number {
  if (!duration || maxDuration.value === 0) return 0
  return (duration / maxDuration.value) * 100
}

function getDurationClass(duration: number | undefined): string {
  if (!duration) return ''
  if (duration < 1000) return 'fast'
  if (duration < 3000) return 'medium'
  return 'slow'
}
</script>

<style scoped>
.slowest-traces {
  background: #0f172a;
  border-radius: 0.5rem;
  border: 1px solid #334155;
  overflow: hidden;
}

.traces-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 1rem 1.5rem;
  background: #1a1f2e;
  border-bottom: 1px solid #334155;
}

.traces-title {
  font-size: 1.125rem;
  font-weight: 600;
  color: #e2e8f0;
  margin: 0;
}

.header-controls {
  display: flex;
  gap: 0.75rem;
}

.sort-select,
.limit-select {
  background: #0f172a;
  border: 1px solid #334155;
  color: #e2e8f0;
  padding: 0.5rem 0.75rem;
  border-radius: 0.375rem;
  font-size: 0.875rem;
  cursor: pointer;
  transition: all 0.2s;
}

.sort-select:hover,
.limit-select:hover {
  border-color: #60a5fa;
}

.sort-select:focus,
.limit-select:focus {
  outline: none;
  border-color: #60a5fa;
}

.empty-state {
  padding: 3rem;
  text-align: center;
}

.empty-text {
  color: #64748b;
  font-size: 0.875rem;
}

.traces-table-container {
  overflow-x: auto;
}

.traces-table {
  width: 100%;
  border-collapse: collapse;
}

.traces-table thead {
  background: #1a1f2e;
  border-bottom: 2px solid #334155;
}

.traces-table th {
  padding: 0.75rem 1rem;
  text-align: left;
  font-size: 0.75rem;
  font-weight: 600;
  color: #94a3b8;
  text-transform: uppercase;
  letter-spacing: 0.05em;
  white-space: nowrap;
}

.th-content {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  cursor: pointer;
  user-select: none;
}

.th-content:hover {
  color: #e2e8f0;
}

.sort-icon {
  width: 1rem;
  height: 1rem;
}

.th-rank {
  width: 50px;
}

.th-name {
  width: auto;
  min-width: 200px;
}

.th-duration {
  width: 200px;
  cursor: pointer;
}

.th-cost {
  width: 100px;
  cursor: pointer;
}

.th-tokens {
  width: 100px;
  cursor: pointer;
}

.th-timestamp {
  width: 150px;
}

.th-action {
  width: 80px;
}

.trace-row {
  border-bottom: 1px solid #1e293b;
  transition: background-color 0.2s;
  cursor: pointer;
}

.trace-row:hover {
  background: #1a1f2e;
}

.trace-row td {
  padding: 1rem;
}

.td-rank {
  font-weight: 600;
  color: #64748b;
  font-family: monospace;
}

.name-cell {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
}

.trace-name {
  color: #e2e8f0;
  font-weight: 500;
}

.trace-id {
  color: #64748b;
  font-size: 0.75rem;
  font-family: monospace;
}

.duration-cell {
  position: relative;
  display: flex;
  align-items: center;
  gap: 0.5rem;
}

.duration-bar {
  position: absolute;
  left: 0;
  top: 50%;
  transform: translateY(-50%);
  height: 4px;
  border-radius: 2px;
  transition: width 0.3s ease;
  opacity: 0.3;
}

.duration-bar.fast {
  background: #10b981;
}

.duration-bar.medium {
  background: #f59e0b;
}

.duration-bar.slow {
  background: #ef4444;
}

.duration-text {
  position: relative;
  z-index: 1;
  color: #cbd5e1;
  font-family: monospace;
  font-size: 0.875rem;
}

.cost-value {
  color: #fbbf24;
  font-family: monospace;
  font-size: 0.875rem;
}

.tokens-value {
  color: #a78bfa;
  font-family: monospace;
  font-size: 0.875rem;
}

.timestamp-value {
  color: #94a3b8;
  font-size: 0.875rem;
}

.view-button {
  background: #3b82f6;
  color: white;
  border: none;
  padding: 0.375rem 0.75rem;
  border-radius: 0.25rem;
  font-size: 0.875rem;
  font-weight: 500;
  cursor: pointer;
  transition: all 0.2s;
}

.view-button:hover {
  background: #2563eb;
  transform: translateY(-1px);
}

.view-button:active {
  transform: translateY(0);
}
</style>

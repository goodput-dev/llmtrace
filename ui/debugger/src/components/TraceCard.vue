<template>
  <div
    class="trace-card"
    :class="{ 'trace-card--bookmarked': trace.bookmarked }"
    @click="$emit('click')"
  >
    <!-- Header -->
    <div class="trace-card__header">
      <div class="trace-card__title-row">
        <h3 class="trace-card__title">
          <span v-if="trace.bookmarked" class="trace-card__bookmark">⭐</span>
          {{ trace.name || 'Unnamed Trace' }}
        </h3>
        <div class="trace-card__badges">
          <span v-if="trace.environment" class="badge badge--env" :class="`badge--${trace.environment}`">
            {{ trace.environment }}
          </span>
          <span v-if="trace.version" class="badge badge--version">
            v{{ trace.version }}
          </span>
        </div>
      </div>
      <div class="trace-card__id-row">
        <span class="trace-card__id">{{ trace.id }}</span>
        <CopyButton :text="trace.id" />
      </div>
    </div>

    <!-- Metrics Row -->
    <div class="trace-card__metrics">
      <div class="metric">
        <div class="metric__label">Created</div>
        <div class="metric__value">{{ formatTimestamp(trace.created_at || trace.timestamp) }}</div>
      </div>
      <div v-if="trace.user_id" class="metric">
        <div class="metric__label">User</div>
        <div class="metric__value metric__value--user">{{ formatUserId(trace.user_id) }}</div>
      </div>
      <div v-if="trace.session_id" class="metric">
        <div class="metric__label">Session</div>
        <div class="metric__value metric__value--mono">{{ formatSessionId(trace.session_id) }}</div>
      </div>
    </div>

    <!-- Input/Output Preview -->
    <div v-if="trace.input || trace.output" class="trace-card__io">
      <div v-if="trace.input" class="io-section">
        <div class="io-section__label">Input</div>
        <div class="io-section__content">{{ formatIO(trace.input) }}</div>
      </div>
      <div v-if="trace.output" class="io-section">
        <div class="io-section__label">Output</div>
        <div class="io-section__content">{{ formatIO(trace.output) }}</div>
      </div>
    </div>

    <!-- Tags -->
    <div v-if="trace.tags && trace.tags.length > 0" class="trace-card__tags">
      <span v-for="tag in trace.tags" :key="tag" class="tag">
        {{ tag }}
      </span>
    </div>

    <!-- Footer with metadata -->
    <div class="trace-card__footer">
      <div class="trace-card__footer-left">
        <span v-if="trace.project_id" class="footer-item">
          <span class="footer-item__icon">📁</span>
          {{ trace.project_id }}
        </span>
        <span v-if="trace.release" class="footer-item">
          <span class="footer-item__icon">🚀</span>
          {{ trace.release }}
        </span>
      </div>
      <div class="trace-card__footer-right">
        <span class="footer-time">{{ formatRelativeTime(trace.created_at || trace.timestamp) }}</span>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import type { Trace } from '@/types/trace'
import {
  formatTimestamp,
  formatRelativeTime,
  formatUserId,
  truncateId,
  extractTextFromJSON,
  truncate
} from '@/utils/formatters'
import CopyButton from './CopyButton.vue'

interface Props {
  trace: Trace
}

defineProps<Props>()

defineEmits<{
  click: []
}>()

function formatSessionId(sessionId: string): string {
  return truncateId(sessionId, 8)
}

function formatIO(data: any): string {
  return truncate(extractTextFromJSON(data), 100)
}
</script>

<style scoped>
.trace-card {
  background: #1a1f2e;
  border: 1px solid #2d3748;
  border-radius: 8px;
  padding: 1rem;
  cursor: pointer;
  transition: all 0.2s ease;
}

.trace-card:hover {
  border-color: #4299e1;
  transform: translateY(-1px);
  box-shadow: 0 4px 12px rgba(66, 153, 225, 0.1);
}

.trace-card--bookmarked {
  border-color: #f59e0b;
}

.trace-card__header {
  margin-bottom: 0.75rem;
}

.trace-card__title-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 0.5rem;
}

.trace-card__title {
  font-size: 1.125rem;
  font-weight: 600;
  color: #e2e8f0;
  margin: 0;
  display: flex;
  align-items: center;
  gap: 0.5rem;
}

.trace-card__bookmark {
  font-size: 1rem;
}

.trace-card__badges {
  display: flex;
  gap: 0.5rem;
}

.badge {
  padding: 0.25rem 0.625rem;
  border-radius: 4px;
  font-size: 0.75rem;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.025em;
}

.badge--env {
  color: white;
}

.badge--production {
  background: #dc2626;
}

.badge--staging {
  background: #f59e0b;
}

.badge--development {
  background: #10b981;
}

.badge--version {
  background: #6366f1;
  color: white;
}

.trace-card__id-row {
  display: flex;
  align-items: center;
  gap: 0.5rem;
}

.trace-card__id {
  font-family: 'SF Mono', Monaco, 'Cascadia Code', monospace;
  font-size: 0.75rem;
  color: #64748b;
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.trace-card__metrics {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
  gap: 1rem;
  margin-bottom: 0.75rem;
  padding: 0.75rem;
  background: #0f1419;
  border-radius: 6px;
}

.metric {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
}

.metric__label {
  font-size: 0.75rem;
  color: #94a3b8;
  text-transform: uppercase;
  letter-spacing: 0.05em;
}

.metric__value {
  font-size: 0.875rem;
  color: #e2e8f0;
  font-weight: 500;
}

.metric__value--user {
  color: #60a5fa;
}

.metric__value--mono {
  font-family: 'SF Mono', Monaco, 'Cascadia Code', monospace;
  font-size: 0.8125rem;
}

.trace-card__io {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 0.75rem;
  margin-bottom: 0.75rem;
}

.io-section {
  background: #0f1419;
  border-radius: 6px;
  padding: 0.75rem;
}

.io-section__label {
  font-size: 0.75rem;
  color: #94a3b8;
  text-transform: uppercase;
  letter-spacing: 0.05em;
  margin-bottom: 0.5rem;
}

.io-section__content {
  font-size: 0.875rem;
  color: #cbd5e1;
  line-height: 1.5;
  font-family: 'SF Mono', Monaco, 'Cascadia Code', monospace;
  overflow: hidden;
  text-overflow: ellipsis;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
}

.trace-card__tags {
  display: flex;
  flex-wrap: wrap;
  gap: 0.5rem;
  margin-bottom: 0.75rem;
}

.tag {
  padding: 0.25rem 0.625rem;
  background: #334155;
  border-radius: 4px;
  font-size: 0.75rem;
  color: #94a3b8;
}

.trace-card__footer {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding-top: 0.75rem;
  border-top: 1px solid #2d3748;
  font-size: 0.75rem;
}

.trace-card__footer-left {
  display: flex;
  gap: 1rem;
  color: #64748b;
}

.footer-item {
  display: flex;
  align-items: center;
  gap: 0.25rem;
}

.footer-item__icon {
  font-size: 0.875rem;
}

.trace-card__footer-right {
  color: #64748b;
}

.footer-time {
  font-style: italic;
}
</style>

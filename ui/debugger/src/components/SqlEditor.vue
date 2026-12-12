<template>
  <div class="sql-editor">
    <!-- Header with controls -->
    <div class="editor-header">
      <div class="header-left">
        <h3 class="title">SQL Query</h3>
        <select v-model="selectedTemplate" @change="loadTemplate" class="template-select">
          <option value="">-- Select Template --</option>
          <option v-for="template in templates" :key="template.name" :value="template.name">
            {{ template.name }}
          </option>
        </select>
      </div>
      <div class="header-right">
        <button @click="executeQuery" :disabled="executing" class="btn btn-primary">
          {{ executing ? 'Executing...' : 'Run (Ctrl+Enter)' }}
        </button>
        <button @click="clearQuery" class="btn btn-secondary">Clear</button>
      </div>
    </div>

    <!-- SQL Input -->
    <div class="editor-area">
      <textarea
        ref="textareaRef"
        v-model="sqlQuery"
        @keydown="handleKeyDown"
        placeholder="SELECT * FROM traces LIMIT 10"
        class="sql-input"
        spellcheck="false"
      ></textarea>
      <div class="line-numbers">
        <div v-for="n in lineCount" :key="n" class="line-number">{{ n }}</div>
      </div>
    </div>

    <!-- Error display -->
    <div v-if="error" class="error-banner">
      <span class="error-icon">!</span>
      <span class="error-message">{{ error }}</span>
      <button @click="error = null" class="error-dismiss">x</button>
    </div>

    <!-- Results -->
    <div v-if="results" class="results-section">
      <div class="results-header">
        <span class="results-info">
          {{ results.row_count }} rows
          <span v-if="results.truncated" class="truncated-warning">(truncated to 10,000)</span>
        </span>
        <div class="results-actions">
          <button @click="copyResults" class="btn btn-small">Copy CSV</button>
          <button @click="downloadResults" class="btn btn-small">Download</button>
        </div>
      </div>

      <div class="results-table-container">
        <table class="results-table">
          <thead>
            <tr>
              <th v-for="col in results.columns" :key="col">{{ col }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="(row, idx) in results.rows" :key="idx">
              <td v-for="col in results.columns" :key="col">
                <span class="cell-value" :class="getCellClass(row[col])">
                  {{ formatCellValue(row[col]) }}
                </span>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>

    <!-- Query History -->
    <div v-if="queryHistory.length > 0" class="history-section">
      <div class="history-header">
        <span>Recent Queries</span>
        <button @click="clearHistory" class="btn btn-small">Clear</button>
      </div>
      <div class="history-list">
        <div
          v-for="(item, idx) in queryHistory.slice(0, 5)"
          :key="idx"
          @click="loadHistory(item)"
          class="history-item"
        >
          <div class="history-query">{{ truncateQuery(item.sql) }}</div>
          <div class="history-meta">
            <span class="history-time">{{ formatTime(item.timestamp) }}</span>
            <span :class="['history-status', item.success ? 'success' : 'error']">
              {{ item.success ? `${item.rowCount} rows` : 'Failed' }}
            </span>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted } from 'vue'

interface QueryResult {
  columns: string[]
  rows: Record<string, any>[]
  row_count: number
  truncated: boolean
}

interface HistoryItem {
  sql: string
  timestamp: Date
  success: boolean
  rowCount?: number
}

interface Template {
  name: string
  description: string
  sql: string
}

// State
const sqlQuery = ref('')
const results = ref<QueryResult | null>(null)
const error = ref<string | null>(null)
const executing = ref(false)
const templates = ref<Template[]>([])
const selectedTemplate = ref('')
const queryHistory = ref<HistoryItem[]>([])
const textareaRef = ref<HTMLTextAreaElement | null>(null)

// Computed
const lineCount = computed(() => {
  return (sqlQuery.value.match(/\n/g) || []).length + 1
})

// Methods
async function fetchSchema() {
  try {
    const response = await fetch('/api/schema')
    if (response.ok) {
      const schema = await response.json()
      templates.value = schema.query_templates || []
    }
  } catch (err) {
    console.error('Failed to fetch schema:', err)
  }
}

async function executeQuery() {
  if (!sqlQuery.value.trim() || executing.value) return

  executing.value = true
  error.value = null
  results.value = null

  try {
    const response = await fetch('/api/query', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ sql: sqlQuery.value })
    })

    const data = await response.json()

    if (!response.ok) {
      throw new Error(data.error || 'Query failed')
    }

    results.value = data as QueryResult

    // Add to history
    addToHistory({
      sql: sqlQuery.value,
      timestamp: new Date(),
      success: true,
      rowCount: data.row_count
    })
  } catch (err: any) {
    error.value = err.message || 'Query execution failed'
    addToHistory({
      sql: sqlQuery.value,
      timestamp: new Date(),
      success: false
    })
  } finally {
    executing.value = false
  }
}

function loadTemplate() {
  if (!selectedTemplate.value) return

  const template = templates.value.find(t => t.name === selectedTemplate.value)
  if (template) {
    sqlQuery.value = template.sql
    results.value = null
    error.value = null
  }
}

function clearQuery() {
  sqlQuery.value = ''
  results.value = null
  error.value = null
  selectedTemplate.value = ''
}

function handleKeyDown(e: KeyboardEvent) {
  // Execute on Ctrl+Enter
  if (e.ctrlKey && e.key === 'Enter') {
    e.preventDefault()
    executeQuery()
  }

  // Tab indentation
  if (e.key === 'Tab') {
    e.preventDefault()
    const textarea = textareaRef.value
    if (!textarea) return

    const start = textarea.selectionStart
    const end = textarea.selectionEnd

    sqlQuery.value = sqlQuery.value.substring(0, start) + '  ' + sqlQuery.value.substring(end)

    // Restore cursor position
    setTimeout(() => {
      textarea.selectionStart = textarea.selectionEnd = start + 2
    }, 0)
  }
}

function getCellClass(value: any): string {
  if (value === null) return 'null'
  if (typeof value === 'number') return 'number'
  if (typeof value === 'boolean') return 'boolean'
  if (typeof value === 'object') return 'json'
  return 'string'
}

function formatCellValue(value: any): string {
  if (value === null) return 'NULL'
  if (typeof value === 'object') {
    return JSON.stringify(value, null, 2)
  }
  return String(value)
}

function copyResults() {
  if (!results.value) return

  const csv = [
    results.value.columns.join(','),
    ...results.value.rows.map(row =>
      results.value!.columns.map(col => {
        const val = row[col]
        if (val === null) return ''
        if (typeof val === 'object') return JSON.stringify(val)
        return String(val).includes(',') ? `"${val}"` : val
      }).join(',')
    )
  ].join('\n')

  navigator.clipboard.writeText(csv)
}

function downloadResults() {
  if (!results.value) return

  const csv = [
    results.value.columns.join(','),
    ...results.value.rows.map(row =>
      results.value!.columns.map(col => {
        const val = row[col]
        if (val === null) return ''
        if (typeof val === 'object') return JSON.stringify(val)
        return String(val).includes(',') ? `"${val}"` : val
      }).join(',')
    )
  ].join('\n')

  const blob = new Blob([csv], { type: 'text/csv' })
  const url = URL.createObjectURL(blob)
  const a = document.createElement('a')
  a.href = url
  a.download = `query_results_${new Date().toISOString().slice(0, 10)}.csv`
  a.click()
  URL.revokeObjectURL(url)
}

function addToHistory(item: HistoryItem) {
  queryHistory.value.unshift(item)
  if (queryHistory.value.length > 20) {
    queryHistory.value.pop()
  }
  // Save to localStorage
  try {
    localStorage.setItem('sqlQueryHistory', JSON.stringify(queryHistory.value))
  } catch (e) {
    // Ignore storage errors
  }
}

function loadHistory(item: HistoryItem) {
  sqlQuery.value = item.sql
  results.value = null
  error.value = null
}

function clearHistory() {
  queryHistory.value = []
  try {
    localStorage.removeItem('sqlQueryHistory')
  } catch (e) {
    // Ignore
  }
}

function truncateQuery(sql: string): string {
  const trimmed = sql.replace(/\s+/g, ' ').trim()
  return trimmed.length > 80 ? trimmed.substring(0, 80) + '...' : trimmed
}

function formatTime(date: Date): string {
  return new Date(date).toLocaleTimeString('en-US', {
    hour: '2-digit',
    minute: '2-digit'
  })
}

// Load history from localStorage
onMounted(() => {
  fetchSchema()

  try {
    const saved = localStorage.getItem('sqlQueryHistory')
    if (saved) {
      queryHistory.value = JSON.parse(saved).map((item: any) => ({
        ...item,
        timestamp: new Date(item.timestamp)
      }))
    }
  } catch (e) {
    // Ignore
  }
})
</script>

<style scoped>
.sql-editor {
  display: flex;
  flex-direction: column;
  height: 100%;
  background: #0a0a0a;
  color: #e0e0e0;
  font-family: 'SF Mono', Monaco, 'Cascadia Code', 'Courier New', monospace;
}

.editor-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 1rem;
  background: #111;
  border-bottom: 1px solid #222;
}

.header-left {
  display: flex;
  align-items: center;
  gap: 1rem;
}

.title {
  font-size: 1rem;
  font-weight: 600;
  margin: 0;
}

.template-select {
  padding: 0.5rem;
  background: #1a1a1a;
  border: 1px solid #333;
  border-radius: 0.25rem;
  color: #e0e0e0;
  font-size: 0.875rem;
  cursor: pointer;
}

.template-select:focus {
  outline: none;
  border-color: #3b82f6;
}

.header-right {
  display: flex;
  gap: 0.5rem;
}

.btn {
  padding: 0.5rem 1rem;
  background: #1a1a1a;
  border: 1px solid #333;
  border-radius: 0.25rem;
  color: #e0e0e0;
  font-size: 0.875rem;
  cursor: pointer;
  transition: all 0.2s;
}

.btn:hover:not(:disabled) {
  background: #222;
  border-color: #444;
}

.btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.btn-primary {
  background: #3b82f6;
  border-color: #3b82f6;
  color: white;
}

.btn-primary:hover:not(:disabled) {
  background: #2563eb;
  border-color: #2563eb;
}

.btn-secondary {
  background: #374151;
  border-color: #4b5563;
}

.btn-small {
  padding: 0.25rem 0.5rem;
  font-size: 0.75rem;
}

.editor-area {
  position: relative;
  display: flex;
  min-height: 150px;
  max-height: 300px;
  background: #0f0f0f;
  border-bottom: 1px solid #222;
}

.line-numbers {
  width: 40px;
  padding: 0.75rem 0.5rem;
  background: #111;
  border-right: 1px solid #222;
  text-align: right;
  color: #4b5563;
  font-size: 0.875rem;
  user-select: none;
  overflow: hidden;
}

.line-number {
  height: 1.5rem;
}

.sql-input {
  flex: 1;
  padding: 0.75rem;
  background: transparent;
  border: none;
  color: #e0e0e0;
  font-family: inherit;
  font-size: 0.875rem;
  line-height: 1.5rem;
  resize: none;
  overflow: auto;
}

.sql-input:focus {
  outline: none;
}

.sql-input::placeholder {
  color: #4b5563;
}

.error-banner {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  padding: 0.75rem 1rem;
  background: #7f1d1d;
  border-bottom: 1px solid #991b1b;
}

.error-icon {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 1.5rem;
  height: 1.5rem;
  background: #ef4444;
  border-radius: 50%;
  color: white;
  font-weight: bold;
  font-size: 0.875rem;
}

.error-message {
  flex: 1;
  font-size: 0.875rem;
}

.error-dismiss {
  padding: 0.25rem 0.5rem;
  background: transparent;
  border: none;
  color: #fca5a5;
  cursor: pointer;
  font-size: 1rem;
}

.error-dismiss:hover {
  color: white;
}

.results-section {
  flex: 1;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  border-bottom: 1px solid #222;
}

.results-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 0.75rem 1rem;
  background: #111;
  border-bottom: 1px solid #222;
}

.results-info {
  font-size: 0.875rem;
  color: #9ca3af;
}

.truncated-warning {
  color: #f59e0b;
  margin-left: 0.5rem;
}

.results-actions {
  display: flex;
  gap: 0.5rem;
}

.results-table-container {
  flex: 1;
  overflow: auto;
}

.results-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 0.875rem;
}

.results-table th,
.results-table td {
  padding: 0.5rem 0.75rem;
  text-align: left;
  border-bottom: 1px solid #222;
  white-space: nowrap;
  max-width: 400px;
  overflow: hidden;
  text-overflow: ellipsis;
}

.results-table th {
  background: #1a1a1a;
  font-weight: 600;
  color: #9ca3af;
  position: sticky;
  top: 0;
}

.results-table tr:hover {
  background: #111;
}

.cell-value.null {
  color: #6b7280;
  font-style: italic;
}

.cell-value.number {
  color: #f59e0b;
}

.cell-value.boolean {
  color: #10b981;
}

.cell-value.json {
  color: #8b5cf6;
  font-size: 0.75rem;
}

.history-section {
  padding: 1rem;
  background: #111;
  border-top: 1px solid #222;
  max-height: 200px;
  overflow: auto;
}

.history-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 0.75rem;
  font-size: 0.875rem;
  font-weight: 600;
  color: #9ca3af;
}

.history-list {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
}

.history-item {
  padding: 0.5rem 0.75rem;
  background: #0a0a0a;
  border: 1px solid #222;
  border-radius: 0.25rem;
  cursor: pointer;
  transition: all 0.2s;
}

.history-item:hover {
  background: #1a1a1a;
  border-color: #333;
}

.history-query {
  font-size: 0.75rem;
  color: #e0e0e0;
  margin-bottom: 0.25rem;
}

.history-meta {
  display: flex;
  justify-content: space-between;
  font-size: 0.625rem;
  color: #6b7280;
}

.history-status.success {
  color: #10b981;
}

.history-status.error {
  color: #ef4444;
}
</style>

<template>
  <div class="sql-query-view">
    <div class="view-header">
      <h1 class="view-title">SQL Query</h1>
      <p class="view-subtitle">Execute read-only SQL queries against the trace database</p>
    </div>

    <div class="main-content">
      <div class="editor-panel">
        <SqlEditor />
      </div>

      <div class="schema-panel">
        <div class="schema-header">
          <h3>Schema Reference</h3>
          <button @click="expandAll" class="btn btn-small">Expand All</button>
        </div>

        <div v-if="schema" class="schema-tables">
          <div
            v-for="table in schema.tables"
            :key="table.name"
            class="table-item"
          >
            <div
              @click="toggleTable(table.name)"
              class="table-header"
            >
              <span class="expand-icon">{{ expandedTables.includes(table.name) ? '-' : '+' }}</span>
              <span class="table-name">{{ table.name }}</span>
              <span class="table-desc">{{ table.description }}</span>
            </div>

            <div v-if="expandedTables.includes(table.name)" class="table-columns">
              <div
                v-for="col in table.columns"
                :key="col.name"
                class="column-item"
                @click="insertColumn(table.name, col.name)"
              >
                <span class="column-name">{{ col.name }}</span>
                <span class="column-type">{{ col.type }}</span>
                <span class="column-desc">{{ col.description }}</span>
              </div>
            </div>
          </div>
        </div>

        <div v-if="schema && schema.query_templates" class="templates-section">
          <h4>Query Templates</h4>
          <div
            v-for="template in schema.query_templates"
            :key="template.name"
            @click="loadTemplate(template)"
            class="template-item"
          >
            <div class="template-name">{{ template.name }}</div>
            <div class="template-desc">{{ template.description }}</div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, onMounted, provide } from 'vue'
import SqlEditor from '@/components/SqlEditor.vue'

interface TableSchema {
  name: string
  description: string
  columns: {
    name: string
    type: string
    description: string
  }[]
}

interface QueryTemplate {
  name: string
  description: string
  sql: string
}

interface Schema {
  tables: TableSchema[]
  query_templates: QueryTemplate[]
}

const schema = ref<Schema | null>(null)
const expandedTables = ref<string[]>([])

// Provide a way to insert text into the editor
const insertQuery = ref<(sql: string) => void>(() => {})
provide('insertQuery', insertQuery)

async function fetchSchema() {
  try {
    const response = await fetch('/api/schema')
    if (response.ok) {
      schema.value = await response.json()
    }
  } catch (err) {
    console.error('Failed to fetch schema:', err)
  }
}

function toggleTable(name: string) {
  const idx = expandedTables.value.indexOf(name)
  if (idx >= 0) {
    expandedTables.value.splice(idx, 1)
  } else {
    expandedTables.value.push(name)
  }
}

function expandAll() {
  if (!schema.value) return
  if (expandedTables.value.length === schema.value.tables.length) {
    expandedTables.value = []
  } else {
    expandedTables.value = schema.value.tables.map(t => t.name)
  }
}

function insertColumn(tableName: string, columnName: string) {
  // Copy to clipboard
  navigator.clipboard.writeText(`${tableName}.${columnName}`)
}

function loadTemplate(template: QueryTemplate) {
  // Emit event or directly set through provide/inject
  // For simplicity, we'll use clipboard
  navigator.clipboard.writeText(template.sql)
}

onMounted(() => {
  fetchSchema()
})
</script>

<style scoped>
.sql-query-view {
  display: flex;
  flex-direction: column;
  height: 100vh;
  background: #0a0a0a;
  color: #e0e0e0;
}

.view-header {
  padding: 1rem 1.5rem;
  background: #111;
  border-bottom: 1px solid #222;
}

.view-title {
  font-size: 1.5rem;
  font-weight: 600;
  margin: 0 0 0.25rem 0;
}

.view-subtitle {
  font-size: 0.875rem;
  color: #6b7280;
  margin: 0;
}

.main-content {
  display: flex;
  flex: 1;
  overflow: hidden;
}

.editor-panel {
  flex: 1;
  overflow: hidden;
  border-right: 1px solid #222;
}

.schema-panel {
  width: 350px;
  display: flex;
  flex-direction: column;
  background: #0f0f0f;
  overflow: hidden;
}

.schema-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 1rem;
  background: #111;
  border-bottom: 1px solid #222;
}

.schema-header h3 {
  font-size: 0.875rem;
  font-weight: 600;
  margin: 0;
  color: #9ca3af;
}

.btn {
  padding: 0.25rem 0.5rem;
  background: #1a1a1a;
  border: 1px solid #333;
  border-radius: 0.25rem;
  color: #e0e0e0;
  font-size: 0.75rem;
  cursor: pointer;
}

.btn:hover {
  background: #222;
}

.btn-small {
  padding: 0.25rem 0.5rem;
  font-size: 0.75rem;
}

.schema-tables {
  flex: 1;
  overflow-y: auto;
  padding: 0.5rem;
}

.table-item {
  margin-bottom: 0.5rem;
  background: #111;
  border: 1px solid #222;
  border-radius: 0.375rem;
  overflow: hidden;
}

.table-header {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.75rem;
  cursor: pointer;
  transition: background 0.2s;
}

.table-header:hover {
  background: #1a1a1a;
}

.expand-icon {
  width: 1rem;
  font-family: monospace;
  color: #6b7280;
}

.table-name {
  font-weight: 600;
  color: #3b82f6;
}

.table-desc {
  font-size: 0.75rem;
  color: #6b7280;
  margin-left: auto;
}

.table-columns {
  border-top: 1px solid #222;
  background: #0a0a0a;
}

.column-item {
  display: grid;
  grid-template-columns: 1fr auto;
  gap: 0.5rem;
  padding: 0.5rem 0.75rem;
  border-bottom: 1px solid #1a1a1a;
  cursor: pointer;
  transition: background 0.2s;
  font-size: 0.75rem;
}

.column-item:last-child {
  border-bottom: none;
}

.column-item:hover {
  background: #1a1a1a;
}

.column-name {
  font-family: 'SF Mono', Monaco, monospace;
  color: #e0e0e0;
}

.column-type {
  color: #f59e0b;
  text-transform: uppercase;
  font-size: 0.625rem;
}

.column-desc {
  grid-column: 1 / -1;
  color: #6b7280;
}

.templates-section {
  border-top: 1px solid #222;
  padding: 1rem;
  background: #111;
}

.templates-section h4 {
  font-size: 0.75rem;
  font-weight: 600;
  color: #9ca3af;
  margin: 0 0 0.75rem 0;
  text-transform: uppercase;
}

.template-item {
  padding: 0.75rem;
  background: #0a0a0a;
  border: 1px solid #222;
  border-radius: 0.25rem;
  margin-bottom: 0.5rem;
  cursor: pointer;
  transition: all 0.2s;
}

.template-item:hover {
  background: #1a1a1a;
  border-color: #333;
}

.template-name {
  font-size: 0.875rem;
  font-weight: 500;
  margin-bottom: 0.25rem;
}

.template-desc {
  font-size: 0.75rem;
  color: #6b7280;
}
</style>

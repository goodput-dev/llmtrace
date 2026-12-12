<template>
  <div class="json-viewer" :class="{ 'json-viewer--collapsed': collapsed && collapsible }">
    <div class="json-header">
      <button
        v-if="collapsible"
        @click="collapsed = !collapsed"
        class="collapse-button"
        :title="collapsed ? 'Expand' : 'Collapse'"
      >
        <svg class="icon" fill="none" stroke="currentColor" viewBox="0 0 24 24">
          <path
            stroke-linecap="round"
            stroke-linejoin="round"
            stroke-width="2"
            :d="collapsed ? 'M9 5l7 7-7 7' : 'M19 9l-7 7-7-7'"
          />
        </svg>
      </button>
      <span class="json-label">
        {{ label }}
        <span v-if="collapsed && collapsible" class="json-preview">{{ preview }}</span>
      </span>
      <div class="json-actions">
        <button
          v-if="!collapsed"
          @click="toggleWordWrap"
          class="action-button"
          :title="wordWrap ? 'Disable word wrap' : 'Enable word wrap'"
        >
          <svg class="icon" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 6h16M4 12h16M4 18h7" />
          </svg>
        </button>
        <button @click="copyToClipboard" class="action-button" :title="copied ? 'Copied!' : 'Copy to clipboard'">
          <svg v-if="!copied" class="icon" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M8 16H6a2 2 0 01-2-2V6a2 2 0 012-2h8a2 2 0 012 2v2m-6 12h8a2 2 0 002-2v-8a2 2 0 00-2-2h-8a2 2 0 00-2 2v8a2 2 0 002 2z" />
          </svg>
          <svg v-else class="icon" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M5 13l4 4L19 7" />
          </svg>
        </button>
      </div>
    </div>
    <pre
      v-if="!collapsed"
      class="json-content"
      :class="{ 'json-content--wrap': wordWrap }"
      v-html="highlightedJson"
    ></pre>
  </div>
</template>

<script setup lang="ts">
import { ref, computed } from 'vue'

interface Props {
  data: any
  label: string
  collapsible?: boolean
}

const props = withDefaults(defineProps<Props>(), {
  collapsible: false
})

const copied = ref(false)
const collapsed = ref(false)
const wordWrap = ref(false)

const highlightedJson = computed(() => {
  if (!props.data) return '<span class="json-null">null</span>'

  const jsonString = JSON.stringify(props.data, null, 2)
  return syntaxHighlight(jsonString)
})

const preview = computed(() => {
  if (!props.data) return 'null'

  const jsonString = JSON.stringify(props.data)
  if (jsonString.length <= 60) return jsonString

  // Extract first key-value pair or array element for preview
  if (typeof props.data === 'object') {
    if (Array.isArray(props.data)) {
      return `[${props.data.length} items]`
    } else {
      const keys = Object.keys(props.data)
      if (keys.length === 0) return '{}'
      return `{${keys.length} keys}`
    }
  }

  return jsonString.substring(0, 60) + '...'
})

function syntaxHighlight(json: string): string {
  json = json.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')

  return json.replace(/("(\\u[a-zA-Z0-9]{4}|\\[^u]|[^\\"])*"(\s*:)?|\b(true|false|null)\b|-?\d+(?:\.\d*)?(?:[eE][+\-]?\d+)?)/g, (match) => {
    let cls = 'json-number'
    if (/^"/.test(match)) {
      if (/:$/.test(match)) {
        cls = 'json-key'
      } else {
        cls = 'json-string'
      }
    } else if (/true|false/.test(match)) {
      cls = 'json-boolean'
    } else if (/null/.test(match)) {
      cls = 'json-null'
    }
    return '<span class="' + cls + '">' + match + '</span>'
  })
}

async function copyToClipboard() {
  try {
    const jsonString = JSON.stringify(props.data, null, 2)
    await navigator.clipboard.writeText(jsonString)
    copied.value = true
    setTimeout(() => {
      copied.value = false
    }, 2000)
  } catch (err) {
    console.error('Failed to copy:', err)
  }
}

function toggleWordWrap() {
  wordWrap.value = !wordWrap.value
}
</script>

<style scoped>
.json-viewer {
  background-color: #0f172a;
  border-radius: 0.375rem;
  overflow: hidden;
}

.json-viewer--collapsed .json-header {
  border-bottom: none;
}

.json-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 0.75rem 1rem;
  background-color: #1e293b;
  border-bottom: 1px solid #334155;
  gap: 0.75rem;
}

.collapse-button {
  display: flex;
  align-items: center;
  padding: 0.25rem;
  background: transparent;
  border: none;
  color: #94a3b8;
  cursor: pointer;
  transition: color 0.2s;
}

.collapse-button:hover {
  color: #cbd5e1;
}

.json-label {
  flex: 1;
  font-size: 0.875rem;
  font-weight: 500;
  color: #94a3b8;
  display: flex;
  align-items: center;
  gap: 0.5rem;
}

.json-preview {
  font-size: 0.75rem;
  color: #64748b;
  font-family: 'Monaco', 'Menlo', 'Ubuntu Mono', 'Consolas', 'source-code-pro', monospace;
}

.json-actions {
  display: flex;
  gap: 0.5rem;
}

.action-button {
  display: flex;
  align-items: center;
  padding: 0.25rem 0.5rem;
  background-color: #334155;
  border: none;
  border-radius: 0.25rem;
  color: #cbd5e1;
  cursor: pointer;
  transition: background-color 0.2s;
}

.action-button:hover {
  background-color: #475569;
}

.copy-button {
  display: flex;
  align-items: center;
  padding: 0.25rem 0.5rem;
  background-color: #334155;
  border: none;
  border-radius: 0.25rem;
  color: #cbd5e1;
  cursor: pointer;
  transition: background-color 0.2s;
}

.copy-button:hover {
  background-color: #475569;
}

.icon {
  width: 1rem;
  height: 1rem;
}

.json-content {
  padding: 1rem;
  margin: 0;
  font-family: 'Monaco', 'Menlo', 'Ubuntu Mono', 'Consolas', 'source-code-pro', monospace;
  font-size: 0.875rem;
  line-height: 1.5;
  overflow-x: auto;
  max-height: 400px;
  overflow-y: auto;
  color: #e2e8f0;
}

.json-content--wrap {
  white-space: pre-wrap;
  word-wrap: break-word;
  overflow-x: hidden;
}

/* JSON syntax highlighting colors */
.json-content :deep(.json-key) {
  color: #60a5fa; /* Blue for keys */
}

.json-content :deep(.json-string) {
  color: #34d399; /* Green for strings */
}

.json-content :deep(.json-number) {
  color: #f59e0b; /* Orange for numbers */
}

.json-content :deep(.json-boolean) {
  color: #a78bfa; /* Purple for booleans */
}

.json-content :deep(.json-null) {
  color: #94a3b8; /* Gray for null */
}
</style>

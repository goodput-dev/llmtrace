<template>
  <div class="fix-with-ai">
    <!-- Main button with dropdown -->
    <div class="button-group">
      <button
        @click="generateAndCopy"
        class="fix-button"
        :class="{ 'loading': generating, 'copied': copied }"
        :disabled="generating"
      >
        <svg v-if="generating" class="button-icon spinning" fill="none" stroke="currentColor" viewBox="0 0 24 24">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15"></path>
        </svg>
        <svg v-else-if="copied" class="button-icon" fill="none" stroke="currentColor" viewBox="0 0 24 24">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M5 13l4 4L19 7"></path>
        </svg>
        <svg v-else class="button-icon" fill="none" stroke="currentColor" viewBox="0 0 24 24">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9.663 17h4.673M12 3v1m6.364 1.636l-.707.707M21 12h-1M4 12H3m3.343-5.657l-.707-.707m2.828 9.9a5 5 0 117.072 0l-.548.547A3.374 3.374 0 0014 18.469V19a2 2 0 11-4 0v-.531c0-.895-.356-1.754-.988-2.386l-.548-.547z"></path>
        </svg>
        <span>{{ buttonText }}</span>
      </button>

      <div class="dropdown-container" ref="dropdownRef">
        <button @click="toggleDropdown" class="dropdown-toggle">
          <svg fill="none" stroke="currentColor" viewBox="0 0 24 24" class="dropdown-icon">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 9l-7 7-7-7"></path>
          </svg>
        </button>

        <div v-if="showDropdown" class="dropdown-menu">
          <button @click="openInClaudeCode" class="dropdown-item">
            <svg fill="none" stroke="currentColor" viewBox="0 0 24 24" class="item-icon">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M10 6H6a2 2 0 00-2 2v10a2 2 0 002 2h10a2 2 0 002-2v-4M14 4h6m0 0v6m0-6L10 14"></path>
            </svg>
            Open in Claude Code
          </button>
          <button @click="showContextPreview" class="dropdown-item">
            <svg fill="none" stroke="currentColor" viewBox="0 0 24 24" class="item-icon">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M15 12a3 3 0 11-6 0 3 3 0 016 0z"></path>
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M2.458 12C3.732 7.943 7.523 5 12 5c4.478 0 8.268 2.943 9.542 7-1.274 4.057-5.064 7-9.542 7-4.477 0-8.268-2.943-9.542-7z"></path>
            </svg>
            Preview Context
          </button>
          <div class="dropdown-divider"></div>
          <div class="dropdown-section-title">Include in context:</div>
          <label class="dropdown-checkbox">
            <input type="checkbox" v-model="includeInput" />
            <span>Input/Output data</span>
          </label>
          <label class="dropdown-checkbox">
            <input type="checkbox" v-model="includeMetadata" />
            <span>Metadata & Model info</span>
          </label>
          <label class="dropdown-checkbox">
            <input type="checkbox" v-model="includeObservationTree" />
            <span>Full observation tree</span>
          </label>
        </div>
      </div>
    </div>

    <!-- Context Preview Modal -->
    <Teleport to="body">
      <div v-if="showPreviewModal" class="modal-overlay" @click.self="showPreviewModal = false">
        <div class="modal-content">
          <div class="modal-header">
            <h3>AI Context Preview</h3>
            <button @click="showPreviewModal = false" class="close-button">
              <svg fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12"></path>
              </svg>
            </button>
          </div>
          <div class="modal-body">
            <div class="context-stats">
              <span class="stat">{{ previewContext.split('\n').length }} lines</span>
              <span class="stat">{{ previewContext.length.toLocaleString() }} chars</span>
              <span class="stat">~{{ Math.ceil(previewContext.length / 4) }} tokens</span>
            </div>
            <pre class="context-preview">{{ previewContext }}</pre>
          </div>
          <div class="modal-footer">
            <button @click="copyContext" class="copy-button">
              <svg fill="none" stroke="currentColor" viewBox="0 0 24 24" class="button-icon">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M8 16H6a2 2 0 01-2-2V6a2 2 0 012-2h8a2 2 0 012 2v2m-6 12h8a2 2 0 002-2v-8a2 2 0 00-2-2h-8a2 2 0 00-2 2v8a2 2 0 002 2z"></path>
              </svg>
              Copy to Clipboard
            </button>
            <button @click="showPreviewModal = false" class="cancel-button">Close</button>
          </div>
        </div>
      </div>
    </Teleport>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted } from 'vue'

interface Observation {
  id: string
  name?: string | null
  observation_type: string
  level?: string | null
  status_message?: string | null
  model?: string | null
  input?: any
  output?: any
  start_time: string
  end_time?: string | null
  latency?: number | null
  input_usage?: number | null
  output_usage?: number | null
  total_cost?: number | null
  parent_observation_id?: string | null
}

interface Trace {
  id: string
  name?: string | null
  environment?: string | null
  user_id?: string | null
  session_id?: string | null
  tags?: string[] | null
}

const props = defineProps<{
  trace: Trace
  observations: Observation[]
}>()

// State
const generating = ref(false)
const copied = ref(false)
const showDropdown = ref(false)
const showPreviewModal = ref(false)
const previewContext = ref('')
const dropdownRef = ref<HTMLElement | null>(null)

// Options
const includeInput = ref(true)
const includeMetadata = ref(true)
const includeObservationTree = ref(true)

// Computed
const hasErrors = computed(() => {
  return props.observations.some(o => o.level === 'ERROR')
})

const buttonText = computed(() => {
  if (generating.value) return 'Generating...'
  if (copied.value) return 'Copied!'
  return hasErrors.value ? 'Debug with AI' : 'Analyze with AI'
})

// Find error observations
const errorObservations = computed(() => {
  return props.observations.filter(o => o.level === 'ERROR')
})

// Generate AI context
function generateContext(): string {
  const sections: string[] = []

  // Header
  sections.push('# LLMTrace Debug Context')
  sections.push('')
  sections.push(`**Trace ID:** \`${props.trace.id}\``)
  if (props.trace.name) {
    sections.push(`**Trace Name:** ${props.trace.name}`)
  }
  sections.push(`**Environment:** ${props.trace.environment || 'unknown'}`)
  sections.push('')

  // Error summary if present
  if (errorObservations.value.length > 0) {
    sections.push('## Errors Detected')
    sections.push('')
    for (const error of errorObservations.value) {
      sections.push(`### ${error.name || 'Error'}`)
      sections.push(`- **Type:** ${error.observation_type}`)
      sections.push(`- **Time:** ${error.start_time}`)
      if (error.status_message) {
        sections.push(`- **Message:** ${error.status_message}`)
      }
      if (error.model) {
        sections.push(`- **Model:** ${error.model}`)
      }
      if (includeInput.value && error.input) {
        sections.push('')
        sections.push('**Input:**')
        sections.push('```json')
        sections.push(JSON.stringify(error.input, null, 2))
        sections.push('```')
      }
      if (includeInput.value && error.output) {
        sections.push('')
        sections.push('**Output:**')
        sections.push('```json')
        sections.push(JSON.stringify(error.output, null, 2))
        sections.push('```')
      }
      sections.push('')
    }
  }

  // Metadata section
  if (includeMetadata.value) {
    sections.push('## Trace Metadata')
    sections.push('')

    // Collect unique models
    const models = [...new Set(props.observations.filter(o => o.model).map(o => o.model))]
    if (models.length > 0) {
      sections.push(`**Models Used:** ${models.join(', ')}`)
    }

    // Calculate totals
    const totalLatency = props.observations.reduce((sum, o) => sum + (o.latency || 0), 0)
    const totalInputTokens = props.observations.reduce((sum, o) => sum + (o.input_usage || 0), 0)
    const totalOutputTokens = props.observations.reduce((sum, o) => sum + (o.output_usage || 0), 0)
    const totalCost = props.observations.reduce((sum, o) => sum + (o.total_cost || 0), 0)

    if (totalLatency > 0) {
      sections.push(`**Total Latency:** ${totalLatency.toFixed(0)}ms`)
    }
    if (totalInputTokens > 0 || totalOutputTokens > 0) {
      sections.push(`**Tokens:** ${totalInputTokens} input / ${totalOutputTokens} output`)
    }
    if (totalCost > 0) {
      sections.push(`**Total Cost:** $${totalCost.toFixed(4)}`)
    }
    sections.push('')
  }

  // Observation tree
  if (includeObservationTree.value) {
    sections.push('## Observation Timeline')
    sections.push('')
    sections.push('```')

    // Build tree structure
    const rootObs = props.observations.filter(o => !o.parent_observation_id)
    const childMap = new Map<string, Observation[]>()
    for (const obs of props.observations) {
      if (obs.parent_observation_id) {
        const children = childMap.get(obs.parent_observation_id) || []
        children.push(obs)
        childMap.set(obs.parent_observation_id, children)
      }
    }

    function renderTree(obs: Observation, indent: number): void {
      const prefix = '  '.repeat(indent)
      const statusIcon = obs.level === 'ERROR' ? '[ERROR]' : '[OK]'
      const duration = obs.latency ? `${obs.latency.toFixed(0)}ms` : '?ms'
      const model = obs.model ? ` (${obs.model})` : ''
      sections.push(`${prefix}${statusIcon} ${obs.observation_type}: ${obs.name || 'unnamed'} - ${duration}${model}`)

      const children = childMap.get(obs.id) || []
      for (const child of children) {
        renderTree(child, indent + 1)
      }
    }

    for (const obs of rootObs) {
      renderTree(obs, 0)
    }

    sections.push('```')
    sections.push('')
  }

  // Request for AI
  sections.push('---')
  sections.push('')
  if (hasErrors.value) {
    sections.push('Please analyze these errors and help me understand:')
    sections.push('1. What caused the error(s)?')
    sections.push('2. What is the likely root cause?')
    sections.push('3. How can I fix this issue?')
    sections.push('4. Are there any patterns or best practices I should follow?')
  } else {
    sections.push('Please analyze this LLM trace and help me understand:')
    sections.push('1. Is this execution pattern optimal?')
    sections.push('2. Are there any potential issues or inefficiencies?')
    sections.push('3. What improvements would you suggest?')
    sections.push('4. Are the token counts and costs reasonable for this operation?')
  }

  return sections.join('\n')
}

// Copy to clipboard
async function generateAndCopy() {
  generating.value = true
  try {
    const context = generateContext()
    await navigator.clipboard.writeText(context)
    copied.value = true
    setTimeout(() => {
      copied.value = false
    }, 2000)
  } catch (err) {
    console.error('Failed to copy:', err)
  } finally {
    generating.value = false
  }
}

// Copy from preview
async function copyContext() {
  try {
    await navigator.clipboard.writeText(previewContext.value)
    showPreviewModal.value = false
    copied.value = true
    setTimeout(() => {
      copied.value = false
    }, 2000)
  } catch (err) {
    console.error('Failed to copy:', err)
  }
}

// Show preview
function showContextPreview() {
  previewContext.value = generateContext()
  showPreviewModal.value = true
  showDropdown.value = false
}

// Open in Claude Code (deep link)
function openInClaudeCode() {
  const context = generateContext()
  // Encode context for URL
  const encoded = encodeURIComponent(context)
  // Try to open Claude Code with the context
  // This uses a custom protocol handler that Claude Code registers
  window.open(`claude-code://analyze?context=${encoded}`, '_blank')
  showDropdown.value = false
}

// Toggle dropdown
function toggleDropdown() {
  showDropdown.value = !showDropdown.value
}

// Close dropdown on outside click
function handleClickOutside(event: MouseEvent) {
  if (dropdownRef.value && !dropdownRef.value.contains(event.target as Node)) {
    showDropdown.value = false
  }
}

onMounted(() => {
  document.addEventListener('click', handleClickOutside)
})

onUnmounted(() => {
  document.removeEventListener('click', handleClickOutside)
})
</script>

<style scoped>
.fix-with-ai {
  display: inline-flex;
}

.button-group {
  display: flex;
  border-radius: 0.5rem;
  overflow: hidden;
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.1);
}

.fix-button {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.5rem 1rem;
  background: linear-gradient(135deg, #8b5cf6, #6366f1);
  color: white;
  border: none;
  font-size: 0.875rem;
  font-weight: 500;
  cursor: pointer;
  transition: all 0.2s;
}

.fix-button:hover:not(:disabled) {
  background: linear-gradient(135deg, #7c3aed, #4f46e5);
}

.fix-button:disabled {
  opacity: 0.7;
  cursor: not-allowed;
}

.fix-button.copied {
  background: linear-gradient(135deg, #10b981, #059669);
}

.fix-button.loading {
  background: linear-gradient(135deg, #6366f1, #8b5cf6);
}

.button-icon {
  width: 1rem;
  height: 1rem;
}

.button-icon.spinning {
  animation: spin 1s linear infinite;
}

@keyframes spin {
  from { transform: rotate(0deg); }
  to { transform: rotate(360deg); }
}

.dropdown-container {
  position: relative;
}

.dropdown-toggle {
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 0.5rem 0.75rem;
  background: linear-gradient(135deg, #7c3aed, #4f46e5);
  color: white;
  border: none;
  border-left: 1px solid rgba(255, 255, 255, 0.2);
  cursor: pointer;
  transition: background 0.2s;
}

.dropdown-toggle:hover {
  background: linear-gradient(135deg, #6d28d9, #4338ca);
}

.dropdown-icon {
  width: 1rem;
  height: 1rem;
}

.dropdown-menu {
  position: absolute;
  top: 100%;
  right: 0;
  margin-top: 0.5rem;
  min-width: 220px;
  background-color: #1e293b;
  border: 1px solid #334155;
  border-radius: 0.5rem;
  box-shadow: 0 10px 25px rgba(0, 0, 0, 0.3);
  z-index: 50;
  overflow: hidden;
}

.dropdown-item {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  width: 100%;
  padding: 0.75rem 1rem;
  background: none;
  border: none;
  color: #e2e8f0;
  font-size: 0.875rem;
  text-align: left;
  cursor: pointer;
  transition: background 0.2s;
}

.dropdown-item:hover {
  background-color: #334155;
}

.item-icon {
  width: 1rem;
  height: 1rem;
  color: #94a3b8;
}

.dropdown-divider {
  height: 1px;
  background-color: #334155;
  margin: 0.5rem 0;
}

.dropdown-section-title {
  padding: 0.5rem 1rem;
  font-size: 0.75rem;
  font-weight: 600;
  color: #94a3b8;
  text-transform: uppercase;
  letter-spacing: 0.05em;
}

.dropdown-checkbox {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  padding: 0.5rem 1rem;
  font-size: 0.875rem;
  color: #e2e8f0;
  cursor: pointer;
}

.dropdown-checkbox:hover {
  background-color: #334155;
}

.dropdown-checkbox input {
  accent-color: #8b5cf6;
}

/* Modal styles */
.modal-overlay {
  position: fixed;
  top: 0;
  left: 0;
  right: 0;
  bottom: 0;
  background-color: rgba(0, 0, 0, 0.7);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 100;
}

.modal-content {
  width: 90%;
  max-width: 800px;
  max-height: 80vh;
  background-color: #1e293b;
  border-radius: 0.75rem;
  display: flex;
  flex-direction: column;
  box-shadow: 0 25px 50px rgba(0, 0, 0, 0.5);
}

.modal-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 1rem 1.5rem;
  border-bottom: 1px solid #334155;
}

.modal-header h3 {
  font-size: 1.25rem;
  font-weight: 600;
  color: #e2e8f0;
  margin: 0;
}

.close-button {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 2rem;
  height: 2rem;
  background: none;
  border: none;
  color: #94a3b8;
  cursor: pointer;
  border-radius: 0.25rem;
  transition: all 0.2s;
}

.close-button:hover {
  background-color: #334155;
  color: #e2e8f0;
}

.close-button svg {
  width: 1.25rem;
  height: 1.25rem;
}

.modal-body {
  flex: 1;
  overflow: auto;
  padding: 1rem 1.5rem;
}

.context-stats {
  display: flex;
  gap: 1.5rem;
  margin-bottom: 1rem;
  padding-bottom: 1rem;
  border-bottom: 1px solid #334155;
}

.context-stats .stat {
  font-size: 0.75rem;
  color: #94a3b8;
  font-weight: 500;
}

.context-preview {
  font-family: 'JetBrains Mono', 'Fira Code', monospace;
  font-size: 0.75rem;
  line-height: 1.6;
  color: #e2e8f0;
  background-color: #0f172a;
  padding: 1rem;
  border-radius: 0.5rem;
  white-space: pre-wrap;
  word-wrap: break-word;
  margin: 0;
  max-height: 50vh;
  overflow: auto;
}

.modal-footer {
  display: flex;
  justify-content: flex-end;
  gap: 0.75rem;
  padding: 1rem 1.5rem;
  border-top: 1px solid #334155;
}

.copy-button {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  padding: 0.5rem 1rem;
  background: linear-gradient(135deg, #8b5cf6, #6366f1);
  color: white;
  border: none;
  border-radius: 0.5rem;
  font-size: 0.875rem;
  font-weight: 500;
  cursor: pointer;
  transition: all 0.2s;
}

.copy-button:hover {
  background: linear-gradient(135deg, #7c3aed, #4f46e5);
}

.cancel-button {
  padding: 0.5rem 1rem;
  background-color: #334155;
  color: #e2e8f0;
  border: none;
  border-radius: 0.5rem;
  font-size: 0.875rem;
  font-weight: 500;
  cursor: pointer;
  transition: background-color 0.2s;
}

.cancel-button:hover {
  background-color: #475569;
}
</style>

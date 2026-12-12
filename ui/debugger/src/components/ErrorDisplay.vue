<template>
  <div class="error-display" :class="{ 'error-display--warning': isWarning }">
    <div class="error-header">
      <div class="error-icon-container">
        <svg v-if="!isWarning" fill="none" stroke="currentColor" viewBox="0 0 24 24" class="error-icon">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 8v4m0 4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z"></path>
        </svg>
        <svg v-else fill="none" stroke="currentColor" viewBox="0 0 24 24" class="warning-icon">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z"></path>
        </svg>
      </div>
      <div class="error-title-container">
        <span class="error-level">{{ level.toUpperCase() }}</span>
        <span v-if="errorType" class="error-type">{{ errorType }}</span>
      </div>
      <CopyButton :text="fullErrorText" showLabel label="Copy Error" />
    </div>

    <div v-if="errorMessage" class="error-message">
      {{ errorMessage }}
    </div>

    <div v-if="stackTrace.length > 0" class="stack-trace">
      <div class="stack-trace-header">
        <span class="stack-trace-label">Stack Trace</span>
        <button @click="showFullStack = !showFullStack" class="toggle-stack-button">
          {{ showFullStack ? 'Show Less' : 'Show All' }} ({{ stackTrace.length }} frames)
        </button>
      </div>
      <div class="stack-trace-frames">
        <div
          v-for="(frame, index) in displayedFrames"
          :key="index"
          class="stack-frame"
          :class="{ 'stack-frame--user-code': isUserCode(frame) }"
        >
          <span class="frame-number">{{ index + 1 }}</span>
          <div class="frame-content">
            <div class="frame-function">{{ frame.function || 'anonymous' }}</div>
            <div v-if="frame.file" class="frame-location">
              <span class="frame-file">{{ frame.file }}</span>
              <span v-if="frame.line" class="frame-line">:{{ frame.line }}</span>
              <span v-if="frame.column" class="frame-column">:{{ frame.column }}</span>
            </div>
          </div>
        </div>
      </div>
    </div>

    <div v-if="errorDetails" class="error-details">
      <JsonViewer :data="errorDetails" label="Error Details" :collapsible="true" />
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed } from 'vue'
import JsonViewer from './JsonViewer.vue'
import CopyButton from './CopyButton.vue'

interface StackFrame {
  function?: string
  file?: string
  line?: number
  column?: number
}

interface Props {
  level: 'error' | 'warning'
  message?: string
  data?: any
}

const props = defineProps<Props>()

const showFullStack = ref(false)

const isWarning = computed(() => props.level === 'warning')

// Parse error information from various sources
const parsedError = computed(() => {
  const result = {
    type: '',
    message: '',
    stack: [] as StackFrame[],
    details: null as any
  }

  if (!props.data) {
    result.message = props.message || ''
    return result
  }

  // Check if it's a standard Error object
  if (typeof props.data === 'object') {
    if (props.data.error) {
      // Error nested in an error field
      return parseErrorObject(props.data.error)
    } else if (props.data.message || props.data.stack) {
      // Direct error object
      return parseErrorObject(props.data)
    } else if (props.data.type && props.data.type.includes('Error')) {
      // Typed error
      result.type = props.data.type
      result.message = props.data.message || props.message || ''
      result.details = props.data
      return result
    }
  }

  // Fallback: treat as generic error details
  result.message = props.message || JSON.stringify(props.data)
  result.details = props.data
  return result
})

function parseErrorObject(errorObj: any) {
  const result = {
    type: errorObj.name || errorObj.type || '',
    message: errorObj.message || '',
    stack: [] as StackFrame[],
    details: null as any
  }

  // Parse stack trace if available
  if (errorObj.stack) {
    if (typeof errorObj.stack === 'string') {
      result.stack = parseStackTrace(errorObj.stack)
    } else if (Array.isArray(errorObj.stack)) {
      result.stack = errorObj.stack
    }
  }

  // Include other error properties as details
  const detailKeys = Object.keys(errorObj).filter(k => !['name', 'type', 'message', 'stack'].includes(k))
  if (detailKeys.length > 0) {
    result.details = {}
    detailKeys.forEach(key => {
      result.details[key] = errorObj[key]
    })
  }

  return result
}

function parseStackTrace(stackString: string): StackFrame[] {
  const frames: StackFrame[] = []
  const lines = stackString.split('\n')

  for (const line of lines) {
    // Skip the error message line
    if (!line.trim() || line.trim() === parsedError.value.message) continue

    // Common stack trace patterns:
    // "at functionName (file:line:column)"
    // "at file:line:column"
    // "functionName@file:line:column"

    const atMatch = line.match(/at\s+(?:([^\s(]+)\s+)?\(?([^:)]+):(\d+):(\d+)\)?/)
    const firefoxMatch = line.match(/([^@]+)@([^:]+):(\d+):(\d+)/)

    if (atMatch) {
      frames.push({
        function: atMatch[1] || undefined,
        file: atMatch[2],
        line: parseInt(atMatch[3]),
        column: parseInt(atMatch[4])
      })
    } else if (firefoxMatch) {
      frames.push({
        function: firefoxMatch[1].trim(),
        file: firefoxMatch[2],
        line: parseInt(firefoxMatch[3]),
        column: parseInt(firefoxMatch[4])
      })
    }
  }

  return frames
}

const errorType = computed(() => parsedError.value.type)
const errorMessage = computed(() => parsedError.value.message || props.message)
const stackTrace = computed(() => parsedError.value.stack)
const errorDetails = computed(() => parsedError.value.details)

const displayedFrames = computed(() => {
  if (showFullStack.value || stackTrace.value.length <= 5) {
    return stackTrace.value
  }
  return stackTrace.value.slice(0, 5)
})

function isUserCode(frame: StackFrame): boolean {
  if (!frame.file) return false

  // Heuristic: user code typically doesn't include node_modules, internal, etc.
  const systemPatterns = ['node_modules', 'node:', 'internal/', '<anonymous>']
  return !systemPatterns.some(pattern => frame.file?.includes(pattern))
}

const fullErrorText = computed(() => {
  let text = `${props.level.toUpperCase()}`
  if (errorType.value) text += `: ${errorType.value}`
  if (errorMessage.value) text += `\n${errorMessage.value}`
  if (stackTrace.value.length > 0) {
    text += '\n\nStack Trace:\n'
    stackTrace.value.forEach((frame, i) => {
      text += `  ${i + 1}. ${frame.function || 'anonymous'}`
      if (frame.file) {
        text += ` (${frame.file}`
        if (frame.line) text += `:${frame.line}`
        if (frame.column) text += `:${frame.column}`
        text += ')'
      }
      text += '\n'
    })
  }
  if (errorDetails.value) {
    text += '\n\nDetails:\n'
    text += JSON.stringify(errorDetails.value, null, 2)
  }
  return text
})
</script>

<style scoped>
.error-display {
  background: #1e1419;
  border: 1px solid #dc2626;
  border-left: 4px solid #dc2626;
  border-radius: 0.375rem;
  padding: 1rem;
  margin: 0.5rem 0;
}

.error-display--warning {
  background: #1e1814;
  border-color: #f59e0b;
  border-left-color: #f59e0b;
}

.error-header {
  display: flex;
  align-items: flex-start;
  gap: 0.75rem;
  margin-bottom: 0.75rem;
}

.error-icon-container {
  flex-shrink: 0;
}

.error-icon {
  width: 1.5rem;
  height: 1.5rem;
  color: #dc2626;
}

.warning-icon {
  width: 1.5rem;
  height: 1.5rem;
  color: #f59e0b;
}

.error-title-container {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
}

.error-level {
  font-size: 0.75rem;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.05em;
  color: #dc2626;
}

.error-display--warning .error-level {
  color: #f59e0b;
}

.error-type {
  font-size: 0.875rem;
  font-weight: 600;
  color: #e2e8f0;
  font-family: 'Monaco', 'Menlo', 'Ubuntu Mono', 'Consolas', 'source-code-pro', monospace;
}

.error-message {
  padding: 0.75rem;
  background: rgba(220, 38, 38, 0.1);
  border-radius: 0.25rem;
  color: #fecaca;
  font-size: 0.875rem;
  line-height: 1.5;
  margin-bottom: 0.75rem;
  white-space: pre-wrap;
  word-wrap: break-word;
}

.error-display--warning .error-message {
  background: rgba(245, 158, 11, 0.1);
  color: #fde68a;
}

.stack-trace {
  margin-top: 0.75rem;
}

.stack-trace-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 0.5rem;
}

.stack-trace-label {
  font-size: 0.75rem;
  font-weight: 600;
  color: #94a3b8;
  text-transform: uppercase;
  letter-spacing: 0.05em;
}

.toggle-stack-button {
  padding: 0.25rem 0.5rem;
  background: #334155;
  border: none;
  border-radius: 0.25rem;
  color: #cbd5e1;
  font-size: 0.75rem;
  cursor: pointer;
  transition: background-color 0.2s;
}

.toggle-stack-button:hover {
  background: #475569;
}

.stack-trace-frames {
  background: #0f1419;
  border-radius: 0.25rem;
  padding: 0.5rem;
  max-height: 400px;
  overflow-y: auto;
}

.stack-frame {
  display: flex;
  gap: 0.75rem;
  padding: 0.5rem;
  border-left: 2px solid #334155;
  transition: all 0.2s;
}

.stack-frame:hover {
  background: #1e293b;
  border-left-color: #475569;
}

.stack-frame--user-code {
  border-left-color: #3b82f6;
  background: rgba(59, 130, 246, 0.05);
}

.stack-frame--user-code:hover {
  background: rgba(59, 130, 246, 0.1);
}

.frame-number {
  flex-shrink: 0;
  width: 2rem;
  text-align: right;
  font-size: 0.75rem;
  color: #64748b;
  font-family: 'Monaco', 'Menlo', 'Ubuntu Mono', 'Consolas', 'source-code-pro', monospace;
}

.frame-content {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
}

.frame-function {
  font-size: 0.875rem;
  color: #e2e8f0;
  font-weight: 500;
  font-family: 'Monaco', 'Menlo', 'Ubuntu Mono', 'Consolas', 'source-code-pro', monospace;
}

.frame-location {
  font-size: 0.8125rem;
  color: #94a3b8;
  font-family: 'Monaco', 'Menlo', 'Ubuntu Mono', 'Consolas', 'source-code-pro', monospace;
}

.frame-file {
  color: #60a5fa;
}

.frame-line,
.frame-column {
  color: #94a3b8;
}

.error-details {
  margin-top: 0.75rem;
}
</style>

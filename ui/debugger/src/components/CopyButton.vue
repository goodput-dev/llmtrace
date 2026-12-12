<template>
  <button
    @click="copyToClipboard"
    :class="['copy-btn', { 'copy-btn--copied': copied }]"
    :title="copied ? 'Copied!' : 'Copy to clipboard'"
  >
    <svg v-if="!copied" class="copy-icon" fill="none" stroke="currentColor" viewBox="0 0 24 24">
      <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M8 16H6a2 2 0 01-2-2V6a2 2 0 012-2h8a2 2 0 012 2v2m-6 12h8a2 2 0 002-2v-8a2 2 0 00-2-2h-8a2 2 0 00-2 2v8a2 2 0 002 2z" />
    </svg>
    <svg v-else class="copy-icon" fill="none" stroke="currentColor" viewBox="0 0 24 24">
      <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M5 13l4 4L19 7" />
    </svg>
    <span v-if="showLabel" class="copy-label">{{ copied ? 'Copied!' : label }}</span>
  </button>
</template>

<script setup lang="ts">
import { ref } from 'vue'

interface Props {
  text: string
  label?: string
  showLabel?: boolean
}

const props = withDefaults(defineProps<Props>(), {
  label: 'Copy',
  showLabel: false
})

const copied = ref(false)
let timeout: number | null = null

async function copyToClipboard() {
  try {
    await navigator.clipboard.writeText(props.text)
    copied.value = true

    if (timeout) clearTimeout(timeout)
    timeout = window.setTimeout(() => {
      copied.value = false
    }, 2000)
  } catch (err) {
    console.error('Failed to copy:', err)
  }
}
</script>

<style scoped>
.copy-btn {
  display: inline-flex;
  align-items: center;
  gap: 0.375rem;
  padding: 0.375rem 0.625rem;
  background: transparent;
  border: 1px solid #4b5563;
  border-radius: 0.375rem;
  color: #9ca3af;
  font-size: 0.875rem;
  cursor: pointer;
  transition: all 0.2s;
}

.copy-btn:hover {
  background: #1f2937;
  border-color: #6b7280;
  color: #e5e7eb;
}

.copy-btn--copied {
  border-color: #10b981;
  color: #10b981;
}

.copy-icon {
  width: 1rem;
  height: 1rem;
}

.copy-label {
  font-weight: 500;
}
</style>

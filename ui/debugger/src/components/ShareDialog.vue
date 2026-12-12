<template>
  <Teleport to="body">
    <Transition name="share-dialog">
      <div v-if="isOpen" class="share-dialog-overlay" @click="close">
        <div class="share-dialog" @click.stop>
          <div class="share-dialog-header">
            <h3 class="dialog-title">Share Trace</h3>
            <button class="close-btn" @click="close">
              <svg fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
              </svg>
            </button>
          </div>

          <div class="share-dialog-content">
            <!-- Existing share links -->
            <div v-if="existingLinks.length > 0" class="existing-links">
              <h4 class="section-title">Active Share Links</h4>
              <div class="links-list">
                <div v-for="link in existingLinks" :key="link.id" class="link-item">
                  <div class="link-info">
                    <span class="link-title">{{ link.title || 'Shared link' }}</span>
                    <span class="link-meta">
                      {{ link.access_count }} views
                      <span v-if="link.expires_at"> · Expires {{ formatExpiry(link.expires_at) }}</span>
                    </span>
                  </div>
                  <div class="link-actions">
                    <button class="copy-btn" @click="copyLink(link.id)" :title="'Copy link'">
                      <svg fill="none" stroke="currentColor" viewBox="0 0 24 24">
                        <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M8 16H6a2 2 0 01-2-2V6a2 2 0 012-2h8a2 2 0 012 2v2m-6 12h8a2 2 0 002-2v-8a2 2 0 00-2-2h-8a2 2 0 00-2 2v8a2 2 0 002 2z" />
                      </svg>
                    </button>
                    <button class="revoke-btn" @click="revokeLink(link.id)" :title="'Revoke link'">
                      <svg fill="none" stroke="currentColor" viewBox="0 0 24 24">
                        <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16" />
                      </svg>
                    </button>
                  </div>
                </div>
              </div>
            </div>

            <!-- Create new share link -->
            <div class="create-link-section">
              <h4 class="section-title">Create New Share Link</h4>

              <div class="form-group">
                <label class="form-label">Title (optional)</label>
                <input
                  v-model="newLinkTitle"
                  type="text"
                  class="form-input"
                  placeholder="Give this share a name..."
                />
              </div>

              <div class="form-group">
                <label class="form-label">Expiration</label>
                <div class="expiry-options">
                  <button
                    v-for="option in expiryOptions"
                    :key="option.value"
                    :class="['expiry-btn', { active: selectedExpiry === option.value }]"
                    @click="selectedExpiry = option.value"
                  >
                    {{ option.label }}
                  </button>
                </div>
              </div>

              <div class="form-group">
                <label class="form-label">Highlight Observation (optional)</label>
                <select v-model="highlightSpanId" class="form-select">
                  <option value="">None</option>
                  <option v-for="obs in observations" :key="obs.id" :value="obs.id">
                    {{ obs.name || obs.observation_type }} ({{ obs.id.substring(0, 8) }}...)
                  </option>
                </select>
              </div>
            </div>

            <!-- Generated link display -->
            <div v-if="generatedLink" class="generated-link">
              <h4 class="section-title">Share Link Created</h4>
              <div class="link-display">
                <input
                  ref="linkInput"
                  type="text"
                  :value="generatedLink"
                  class="link-input"
                  readonly
                />
                <button class="copy-link-btn" @click="copyGeneratedLink">
                  {{ copied ? 'Copied!' : 'Copy' }}
                </button>
              </div>
            </div>
          </div>

          <div class="share-dialog-footer">
            <button class="cancel-btn" @click="close">Cancel</button>
            <button class="create-btn" @click="createShareLink" :disabled="loading">
              {{ loading ? 'Creating...' : 'Create Share Link' }}
            </button>
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<script setup lang="ts">
import { ref, watch, onMounted } from 'vue'

interface ShareLink {
  id: string
  trace_id: string
  title?: string
  highlight_span_id?: string
  expires_at?: string
  is_active: boolean
  access_count: number
  created_at: string
}

interface Observation {
  id: string
  name?: string
  observation_type: string
}

interface Props {
  isOpen: boolean
  traceId: string
  observations?: Observation[]
}

const props = withDefaults(defineProps<Props>(), {
  observations: () => []
})

const emit = defineEmits<{
  close: []
  linkCreated: [url: string]
}>()

// State
const existingLinks = ref<ShareLink[]>([])
const newLinkTitle = ref('')
const selectedExpiry = ref('7d')
const highlightSpanId = ref('')
const generatedLink = ref('')
const copied = ref(false)
const loading = ref(false)
const linkInput = ref<HTMLInputElement>()

// Expiry options
const expiryOptions = [
  { label: '1 hour', value: '1h' },
  { label: '24 hours', value: '24h' },
  { label: '7 days', value: '7d' },
  { label: '30 days', value: '30d' },
  { label: 'Never', value: 'never' }
]

// Fetch existing share links
async function fetchExistingLinks() {
  try {
    const response = await fetch(`/api/traces/${props.traceId}/shares`)
    if (response.ok) {
      const data = await response.json()
      existingLinks.value = data.links.filter((l: ShareLink) => l.is_active)
    }
  } catch (error) {
    console.error('Failed to fetch share links:', error)
  }
}

// Create a new share link
async function createShareLink() {
  loading.value = true
  try {
    const params = new URLSearchParams()
    params.append('expires', selectedExpiry.value)
    if (newLinkTitle.value) {
      params.append('title', newLinkTitle.value)
    }
    if (highlightSpanId.value) {
      params.append('highlight_span_id', highlightSpanId.value)
    }

    const response = await fetch(`/api/traces/${props.traceId}/share?${params}`, {
      method: 'POST'
    })

    if (response.ok) {
      const data = await response.json()
      generatedLink.value = data.url
      emit('linkCreated', data.url)

      // Refresh the links list
      await fetchExistingLinks()

      // Reset form
      newLinkTitle.value = ''
      highlightSpanId.value = ''
    } else {
      const error = await response.json()
      console.error('Failed to create share link:', error)
    }
  } catch (error) {
    console.error('Failed to create share link:', error)
  } finally {
    loading.value = false
  }
}

// Copy link to clipboard
async function copyLink(linkId: string) {
  const baseUrl = window.location.origin
  const url = `${baseUrl}/share/${linkId}`
  await navigator.clipboard.writeText(url)
}

async function copyGeneratedLink() {
  if (generatedLink.value) {
    await navigator.clipboard.writeText(generatedLink.value)
    copied.value = true
    setTimeout(() => {
      copied.value = false
    }, 2000)
  }
}

// Revoke a share link
async function revokeLink(linkId: string) {
  if (!confirm('Are you sure you want to revoke this share link? It will no longer be accessible.')) {
    return
  }

  try {
    const response = await fetch(`/api/traces/${props.traceId}/share/${linkId}`, {
      method: 'DELETE'
    })

    if (response.ok) {
      // Remove from list
      existingLinks.value = existingLinks.value.filter(l => l.id !== linkId)
    }
  } catch (error) {
    console.error('Failed to revoke share link:', error)
  }
}

// Format expiry date
function formatExpiry(expiresAt: string): string {
  const date = new Date(expiresAt)
  const now = new Date()
  const diff = date.getTime() - now.getTime()

  if (diff < 0) {
    return 'Expired'
  }

  const hours = Math.floor(diff / (1000 * 60 * 60))
  if (hours < 24) {
    return `in ${hours}h`
  }

  const days = Math.floor(hours / 24)
  return `in ${days}d`
}

// Close dialog
function close() {
  emit('close')
  generatedLink.value = ''
  copied.value = false
}

// Watch for dialog open
watch(() => props.isOpen, (isOpen) => {
  if (isOpen) {
    fetchExistingLinks()
  }
})

// Initial fetch if already open
onMounted(() => {
  if (props.isOpen) {
    fetchExistingLinks()
  }
})
</script>

<style scoped>
.share-dialog-overlay {
  position: fixed;
  top: 0;
  left: 0;
  right: 0;
  bottom: 0;
  background-color: rgba(10, 14, 20, 0.85);
  backdrop-filter: blur(8px);
  z-index: 9999;
  display: flex;
  align-items: center;
  justify-content: center;
}

.share-dialog {
  width: 100%;
  max-width: 500px;
  background-color: #0d1117;
  border-radius: 8px;
  box-shadow: 0 25px 50px -12px rgba(0, 0, 0, 0.8);
  border: 1px solid #1c2128;
  overflow: hidden;
}

.share-dialog-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 1rem 1.25rem;
  border-bottom: 1px solid #1c2128;
}

.dialog-title {
  font-size: 1rem;
  font-weight: 600;
  color: #e0e0e0;
  margin: 0;
}

.close-btn {
  background: none;
  border: none;
  padding: 0.25rem;
  cursor: pointer;
  color: #8b949e;
  transition: color 0.2s;
}

.close-btn:hover {
  color: #e0e0e0;
}

.close-btn svg {
  width: 1.25rem;
  height: 1.25rem;
}

.share-dialog-content {
  padding: 1.25rem;
  max-height: 60vh;
  overflow-y: auto;
}

.section-title {
  font-size: 0.75rem;
  font-weight: 600;
  color: #8b949e;
  text-transform: uppercase;
  letter-spacing: 0.05em;
  margin: 0 0 0.75rem 0;
}

.existing-links {
  margin-bottom: 1.5rem;
  padding-bottom: 1.5rem;
  border-bottom: 1px solid #1c2128;
}

.links-list {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
}

.link-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0.75rem;
  background: #161b22;
  border-radius: 6px;
  border: 1px solid #1c2128;
}

.link-info {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
}

.link-title {
  font-size: 0.875rem;
  color: #e0e0e0;
}

.link-meta {
  font-size: 0.75rem;
  color: #6b7280;
}

.link-actions {
  display: flex;
  gap: 0.5rem;
}

.copy-btn,
.revoke-btn {
  background: none;
  border: none;
  padding: 0.375rem;
  cursor: pointer;
  border-radius: 4px;
  transition: all 0.2s;
}

.copy-btn {
  color: #3b82f6;
}

.copy-btn:hover {
  background: #3b82f620;
}

.revoke-btn {
  color: #ef4444;
}

.revoke-btn:hover {
  background: #ef444420;
}

.copy-btn svg,
.revoke-btn svg {
  width: 1rem;
  height: 1rem;
}

.create-link-section {
  margin-bottom: 1.5rem;
}

.form-group {
  margin-bottom: 1rem;
}

.form-label {
  display: block;
  font-size: 0.75rem;
  font-weight: 500;
  color: #9ca3af;
  margin-bottom: 0.5rem;
}

.form-input,
.form-select {
  width: 100%;
  padding: 0.5rem 0.75rem;
  background: #161b22;
  border: 1px solid #1c2128;
  border-radius: 6px;
  color: #e0e0e0;
  font-size: 0.875rem;
  transition: border-color 0.2s;
}

.form-input:focus,
.form-select:focus {
  outline: none;
  border-color: #3b82f6;
}

.form-input::placeholder {
  color: #6b7280;
}

.expiry-options {
  display: flex;
  gap: 0.5rem;
  flex-wrap: wrap;
}

.expiry-btn {
  padding: 0.375rem 0.75rem;
  background: #161b22;
  border: 1px solid #1c2128;
  border-radius: 6px;
  color: #9ca3af;
  font-size: 0.75rem;
  cursor: pointer;
  transition: all 0.2s;
}

.expiry-btn:hover {
  border-color: #3b82f6;
  color: #e0e0e0;
}

.expiry-btn.active {
  background: #3b82f6;
  border-color: #3b82f6;
  color: white;
}

.generated-link {
  padding: 1rem;
  background: #162a21;
  border: 1px solid #00d4aa50;
  border-radius: 6px;
}

.link-display {
  display: flex;
  gap: 0.5rem;
}

.link-input {
  flex: 1;
  padding: 0.5rem 0.75rem;
  background: #0d1117;
  border: 1px solid #1c2128;
  border-radius: 6px;
  color: #e0e0e0;
  font-size: 0.75rem;
  font-family: monospace;
}

.copy-link-btn {
  padding: 0.5rem 1rem;
  background: #00d4aa;
  border: none;
  border-radius: 6px;
  color: #0d1117;
  font-size: 0.75rem;
  font-weight: 600;
  cursor: pointer;
  transition: background 0.2s;
}

.copy-link-btn:hover {
  background: #00b894;
}

.share-dialog-footer {
  display: flex;
  justify-content: flex-end;
  gap: 0.75rem;
  padding: 1rem 1.25rem;
  border-top: 1px solid #1c2128;
  background: #0a0e14;
}

.cancel-btn {
  padding: 0.5rem 1rem;
  background: transparent;
  border: 1px solid #1c2128;
  border-radius: 6px;
  color: #9ca3af;
  font-size: 0.875rem;
  cursor: pointer;
  transition: all 0.2s;
}

.cancel-btn:hover {
  border-color: #30363d;
  color: #e0e0e0;
}

.create-btn {
  padding: 0.5rem 1rem;
  background: #3b82f6;
  border: none;
  border-radius: 6px;
  color: white;
  font-size: 0.875rem;
  font-weight: 500;
  cursor: pointer;
  transition: background 0.2s;
}

.create-btn:hover:not(:disabled) {
  background: #2563eb;
}

.create-btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

/* Transitions */
.share-dialog-enter-active,
.share-dialog-leave-active {
  transition: opacity 0.2s ease;
}

.share-dialog-enter-from,
.share-dialog-leave-to {
  opacity: 0;
}

.share-dialog-enter-active .share-dialog,
.share-dialog-leave-active .share-dialog {
  transition: transform 0.2s ease, opacity 0.2s ease;
}

.share-dialog-enter-from .share-dialog,
.share-dialog-leave-to .share-dialog {
  transform: scale(0.95);
  opacity: 0;
}

/* Scrollbar styling */
.share-dialog-content::-webkit-scrollbar {
  width: 8px;
}

.share-dialog-content::-webkit-scrollbar-track {
  background: #0a0e14;
  border-radius: 4px;
}

.share-dialog-content::-webkit-scrollbar-thumb {
  background: #1c2128;
  border-radius: 4px;
}

.share-dialog-content::-webkit-scrollbar-thumb:hover {
  background: #30363d;
}
</style>

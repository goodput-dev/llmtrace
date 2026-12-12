<template>
  <div class="min-h-screen bg-gray-50 dark:bg-gray-900">
    <DashboardNav />

    <main class="ml-64 p-8">
      <div class="mb-8">
        <h1 class="text-3xl font-bold text-gray-900 dark:text-white">
          Settings
        </h1>
        <p class="mt-2 text-gray-600 dark:text-gray-400">
          Manage your API keys and account settings
        </p>
      </div>

      <div class="grid gap-6 lg:grid-cols-3">
        <!-- Sidebar -->
        <div class="lg:col-span-1">
          <UCard>
            <nav class="space-y-1">
              <button
                v-for="tab in tabs"
                :key="tab.id"
                :class="[
                  'flex w-full items-center gap-3 rounded-md px-3 py-2 text-sm font-medium transition-colors',
                  activeTab === tab.id
                    ? 'bg-blue-50 text-blue-600 dark:bg-blue-900/20 dark:text-blue-400'
                    : 'text-gray-700 hover:bg-gray-50 dark:text-gray-300 dark:hover:bg-gray-800',
                ]"
                @click="activeTab = tab.id"
              >
                <UIcon :name="tab.icon" class="h-5 w-5" />
                {{ tab.label }}
              </button>
            </nav>
          </UCard>
        </div>

        <!-- Content -->
        <div class="lg:col-span-2">
          <!-- API Keys Tab -->
          <div v-if="activeTab === 'api-keys'">
            <UCard>
              <template #header>
                <div class="flex items-center justify-between">
                  <div>
                    <h2 class="text-xl font-semibold">API Keys</h2>
                    <p class="mt-1 text-sm text-gray-500">
                      Manage API keys for authenticating with LLMTrace
                    </p>
                  </div>
                  <UButton icon="i-heroicons-plus" @click="showCreateModal = true">
                    Create Key
                  </UButton>
                </div>
              </template>

              <div v-if="keysLoading" class="flex justify-center py-8">
                <UIcon name="i-heroicons-arrow-path" class="h-6 w-6 animate-spin text-gray-400" />
              </div>

              <div v-else-if="apiKeys.length === 0" class="py-8 text-center">
                <UIcon name="i-heroicons-key" class="mx-auto h-12 w-12 text-gray-400" />
                <p class="mt-4 text-gray-600 dark:text-gray-400">No API keys yet</p>
                <p class="mt-2 text-sm text-gray-500">
                  Create an API key to start sending traces
                </p>
              </div>

              <div v-else class="divide-y divide-gray-200 dark:divide-gray-700">
                <div
                  v-for="key in apiKeys"
                  :key="key.id"
                  class="flex items-center justify-between py-4"
                >
                  <div>
                    <p class="font-medium">{{ key.name }}</p>
                    <p class="mt-1 font-mono text-sm text-gray-500">
                      {{ key.key_prefix }}...
                    </p>
                    <div class="mt-2 flex items-center gap-3 text-xs text-gray-500">
                      <span>Created {{ formatDate(key.created_at) }}</span>
                      <span v-if="key.last_used_at">
                        Last used {{ formatDate(key.last_used_at) }}
                      </span>
                      <span v-if="key.expires_at" class="text-yellow-600">
                        Expires {{ formatDate(key.expires_at) }}
                      </span>
                    </div>
                  </div>
                  <div class="flex items-center gap-2">
                    <UBadge
                      v-for="scope in key.scopes"
                      :key="scope"
                      color="gray"
                      variant="subtle"
                      size="xs"
                    >
                      {{ scope }}
                    </UBadge>
                    <UButton
                      variant="ghost"
                      color="red"
                      icon="i-heroicons-trash"
                      size="xs"
                      @click="confirmDeleteKey(key)"
                    />
                  </div>
                </div>
              </div>
            </UCard>
          </div>

          <!-- Profile Tab -->
          <div v-if="activeTab === 'profile'">
            <UCard>
              <template #header>
                <h2 class="text-xl font-semibold">Profile</h2>
              </template>

              <UForm :state="profileForm" class="space-y-4" @submit="saveProfile">
                <UFormGroup label="Name" name="name">
                  <UInput v-model="profileForm.name" />
                </UFormGroup>

                <UFormGroup label="Email" name="email">
                  <UInput v-model="profileForm.email" type="email" disabled />
                  <template #hint>
                    <span class="text-xs text-gray-500">Email cannot be changed</span>
                  </template>
                </UFormGroup>

                <UButton type="submit">Save changes</UButton>
              </UForm>
            </UCard>
          </div>

          <!-- Team Tab -->
          <div v-if="activeTab === 'team'">
            <UCard>
              <template #header>
                <div class="flex items-center justify-between">
                  <div>
                    <h2 class="text-xl font-semibold">Team</h2>
                    <p class="mt-1 text-sm text-gray-500">
                      Manage team members and permissions
                    </p>
                  </div>
                  <UButton icon="i-heroicons-plus" disabled>
                    Invite Member
                  </UButton>
                </div>
              </template>

              <div class="py-8 text-center text-gray-500">
                <UIcon name="i-heroicons-users" class="mx-auto h-12 w-12 text-gray-400" />
                <p class="mt-4">Team management coming soon</p>
              </div>
            </UCard>
          </div>

          <!-- Billing Tab -->
          <div v-if="activeTab === 'billing'">
            <UCard>
              <template #header>
                <h2 class="text-xl font-semibold">Billing</h2>
              </template>

              <div class="space-y-6">
                <div class="rounded-lg bg-gray-50 p-4 dark:bg-gray-800">
                  <p class="text-sm font-medium text-gray-500">Current Plan</p>
                  <p class="mt-1 text-2xl font-bold">Free</p>
                  <p class="mt-2 text-sm text-gray-500">
                    10,000 traces/month included
                  </p>
                </div>

                <UButton variant="outline" disabled>
                  Upgrade Plan
                </UButton>
              </div>
            </UCard>
          </div>
        </div>
      </div>
    </main>

    <!-- Create API Key Modal -->
    <UModal v-model="showCreateModal">
      <UCard>
        <template #header>
          <h3 class="text-lg font-semibold">Create API Key</h3>
        </template>

        <UForm :state="newKeyForm" class="space-y-4" @submit="createKey">
          <UFormGroup label="Name" name="name" required>
            <UInput
              v-model="newKeyForm.name"
              placeholder="e.g., Production API Key"
            />
          </UFormGroup>

          <UFormGroup label="Expiration" name="expires_in_days">
            <USelect
              v-model="newKeyForm.expires_in_days"
              :options="expirationOptions"
            />
          </UFormGroup>

          <UFormGroup label="Scopes" name="scopes">
            <div class="space-y-2">
              <UCheckbox
                v-for="scope in scopeOptions"
                :key="scope.value"
                v-model="newKeyForm.scopes"
                :value="scope.value"
                :label="scope.label"
              />
            </div>
          </UFormGroup>
        </UForm>

        <template #footer>
          <div class="flex justify-end gap-2">
            <UButton variant="outline" @click="showCreateModal = false">
              Cancel
            </UButton>
            <UButton @click="createKey">Create Key</UButton>
          </div>
        </template>
      </UCard>
    </UModal>

    <!-- Show Created Key Modal -->
    <UModal v-model="showKeyModal">
      <UCard>
        <template #header>
          <h3 class="text-lg font-semibold">API Key Created</h3>
        </template>

        <div class="space-y-4">
          <UAlert color="yellow" variant="subtle" title="Copy your API key now">
            This is the only time you'll see this key. Make sure to copy it.
          </UAlert>

          <div class="rounded-md bg-gray-100 p-4 dark:bg-gray-800">
            <p class="font-mono text-sm break-all">{{ createdKeySecret }}</p>
          </div>

          <UButton block icon="i-heroicons-clipboard" @click="copyCreatedKey">
            Copy to clipboard
          </UButton>
        </div>

        <template #footer>
          <UButton block variant="outline" @click="showKeyModal = false">
            Done
          </UButton>
        </template>
      </UCard>
    </UModal>

    <!-- Delete Confirmation Modal -->
    <UModal v-model="showDeleteModal">
      <UCard>
        <template #header>
          <h3 class="text-lg font-semibold">Delete API Key</h3>
        </template>

        <p class="text-gray-600 dark:text-gray-400">
          Are you sure you want to delete "{{ keyToDelete?.name }}"? This action cannot be undone.
        </p>

        <template #footer>
          <div class="flex justify-end gap-2">
            <UButton variant="outline" @click="showDeleteModal = false">
              Cancel
            </UButton>
            <UButton color="red" @click="deleteKey">Delete</UButton>
          </div>
        </template>
      </UCard>
    </UModal>
  </div>
</template>

<script setup lang="ts">
import type { ApiKey } from '~/types'

const { apiKeys, loading: keysLoading, fetchApiKeys, createApiKey, deleteApiKey } = useApiKeys()

// State
const activeTab = ref('api-keys')
const showCreateModal = ref(false)
const showKeyModal = ref(false)
const showDeleteModal = ref(false)
const keyToDelete = ref<ApiKey | null>(null)
const createdKeySecret = ref('')

const tabs = [
  { id: 'api-keys', label: 'API Keys', icon: 'i-heroicons-key' },
  { id: 'profile', label: 'Profile', icon: 'i-heroicons-user' },
  { id: 'team', label: 'Team', icon: 'i-heroicons-users' },
  { id: 'billing', label: 'Billing', icon: 'i-heroicons-credit-card' },
]

const profileForm = reactive({
  name: '',
  email: '',
})

const newKeyForm = reactive({
  name: '',
  expires_in_days: undefined as number | undefined,
  scopes: ['traces:read', 'traces:write'],
})

const expirationOptions = [
  { label: 'Never expires', value: undefined },
  { label: '30 days', value: 30 },
  { label: '90 days', value: 90 },
  { label: '1 year', value: 365 },
]

const scopeOptions = [
  { value: 'traces:read', label: 'Read traces' },
  { value: 'traces:write', label: 'Write traces' },
  { value: 'admin', label: 'Admin access' },
]

// Methods
async function createKey() {
  const result = await createApiKey({
    name: newKeyForm.name,
    expires_in_days: newKeyForm.expires_in_days,
    scopes: newKeyForm.scopes,
  })

  if (result) {
    createdKeySecret.value = result.secret
    showCreateModal.value = false
    showKeyModal.value = true
    newKeyForm.name = ''
    newKeyForm.expires_in_days = undefined
    newKeyForm.scopes = ['traces:read', 'traces:write']
  }
}

function confirmDeleteKey(key: ApiKey) {
  keyToDelete.value = key
  showDeleteModal.value = true
}

async function deleteKey() {
  if (keyToDelete.value) {
    await deleteApiKey(keyToDelete.value.id)
    showDeleteModal.value = false
    keyToDelete.value = null
  }
}

function copyCreatedKey() {
  navigator.clipboard.writeText(createdKeySecret.value)
}

function saveProfile() {
  // TODO: Implement profile save
  console.log('Save profile:', profileForm)
}

function formatDate(date: string): string {
  return new Date(date).toLocaleDateString()
}

// Fetch on mount
onMounted(() => {
  fetchApiKeys()
})
</script>

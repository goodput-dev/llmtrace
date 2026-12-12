<template>
  <div class="min-h-screen bg-gray-50 dark:bg-gray-900">
    <DashboardNav />

    <main class="ml-64 p-8">
      <div class="mb-8 flex items-center justify-between">
        <div>
          <h1 class="text-3xl font-bold text-gray-900 dark:text-white">
            Traces
          </h1>
          <p class="mt-2 text-gray-600 dark:text-gray-400">
            Browse and search all traces
          </p>
        </div>
        <div class="flex gap-2">
          <UButton
            icon="i-heroicons-arrow-path"
            :loading="loading"
            variant="outline"
            @click="refreshTraces"
          >
            Refresh
          </UButton>
        </div>
      </div>

      <!-- Filters -->
      <UCard class="mb-6">
        <div class="flex flex-wrap gap-4">
          <UInput
            v-model="searchQuery"
            icon="i-heroicons-magnifying-glass"
            placeholder="Search by name, ID, or tag..."
            class="w-64"
            @keyup.enter="applyFilters"
          />

          <USelect
            v-model="filters.environment"
            :options="environmentOptions"
            placeholder="Environment"
            class="w-40"
            @change="applyFilters"
          />

          <USelect
            v-model="filters.has_error"
            :options="errorFilterOptions"
            placeholder="Status"
            class="w-32"
            @change="applyFilters"
          />

          <UPopover>
            <UButton variant="outline" icon="i-heroicons-calendar">
              {{ dateRangeLabel }}
            </UButton>

            <template #panel>
              <div class="p-4 space-y-4">
                <div>
                  <label class="text-sm font-medium text-gray-700 dark:text-gray-300">From</label>
                  <UInput
                    v-model="filters.start_time"
                    type="datetime-local"
                    class="mt-1"
                  />
                </div>
                <div>
                  <label class="text-sm font-medium text-gray-700 dark:text-gray-300">To</label>
                  <UInput
                    v-model="filters.end_time"
                    type="datetime-local"
                    class="mt-1"
                  />
                </div>
                <UButton size="sm" @click="applyFilters">Apply</UButton>
              </div>
            </template>
          </UPopover>

          <UButton
            v-if="hasActiveFilters"
            variant="ghost"
            icon="i-heroicons-x-mark"
            @click="clearFilters"
          >
            Clear filters
          </UButton>
        </div>
      </UCard>

      <!-- Traces Table -->
      <UCard>
        <div v-if="loading" class="flex justify-center py-12">
          <UIcon name="i-heroicons-arrow-path" class="h-8 w-8 animate-spin text-gray-400" />
        </div>

        <div v-else-if="error" class="py-12 text-center">
          <UIcon name="i-heroicons-exclamation-triangle" class="mx-auto h-12 w-12 text-red-400" />
          <p class="mt-4 text-gray-600 dark:text-gray-400">{{ error }}</p>
          <UButton class="mt-4" @click="refreshTraces">Try again</UButton>
        </div>

        <div v-else-if="filteredTraces.length === 0" class="py-12 text-center">
          <UIcon name="i-heroicons-document-magnifying-glass" class="mx-auto h-12 w-12 text-gray-400" />
          <p class="mt-4 text-gray-600 dark:text-gray-400">No traces found</p>
          <p class="mt-2 text-sm text-gray-500">
            {{ hasActiveFilters ? 'Try adjusting your filters' : 'Start sending traces to see them here' }}
          </p>
        </div>

        <UTable
          v-else
          :rows="filteredTraces"
          :columns="columns"
          :ui="{ td: { base: 'max-w-xs truncate' } }"
          @select="handleRowSelect"
        >
          <template #name-data="{ row }">
            <div class="flex items-center gap-2">
              <NuxtLink
                :to="`/traces/${row.id}`"
                class="font-medium text-blue-600 hover:underline dark:text-blue-400"
              >
                {{ row.name || 'Unnamed trace' }}
              </NuxtLink>
              <UBadge
                v-if="isNew(row.timestamp)"
                color="green"
                variant="subtle"
                size="xs"
              >
                NEW
              </UBadge>
            </div>
            <p class="text-xs text-gray-500">{{ row.id }}</p>
          </template>

          <template #timestamp-data="{ row }">
            <div>
              <p class="text-sm">{{ formatTimestamp(row.timestamp) }}</p>
              <p class="text-xs text-gray-500">{{ formatDate(row.timestamp) }}</p>
            </div>
          </template>

          <template #environment-data="{ row }">
            <UBadge
              v-if="row.environment"
              :color="getEnvironmentColor(row.environment)"
              variant="subtle"
            >
              {{ row.environment }}
            </UBadge>
            <span v-else class="text-gray-400">-</span>
          </template>

          <template #user_id-data="{ row }">
            <span class="text-sm">{{ row.user_id || '-' }}</span>
          </template>

          <template #tags-data="{ row }">
            <div class="flex flex-wrap gap-1">
              <UBadge
                v-for="tag in (row.tags || []).slice(0, 3)"
                :key="tag"
                color="gray"
                variant="subtle"
                size="xs"
              >
                {{ tag }}
              </UBadge>
              <span v-if="(row.tags || []).length > 3" class="text-xs text-gray-400">
                +{{ row.tags.length - 3 }}
              </span>
            </div>
          </template>

          <template #actions-data="{ row }">
            <UDropdown :items="getRowActions(row)">
              <UButton
                color="gray"
                variant="ghost"
                icon="i-heroicons-ellipsis-horizontal"
              />
            </UDropdown>
          </template>
        </UTable>

        <!-- Pagination -->
        <div v-if="filteredTraces.length > 0" class="mt-4 flex items-center justify-between border-t border-gray-200 pt-4 dark:border-gray-700">
          <p class="text-sm text-gray-500">
            Showing {{ filteredTraces.length }} traces
          </p>
          <div class="flex gap-2">
            <UButton
              variant="outline"
              size="sm"
              :disabled="currentPage === 1"
              @click="currentPage--"
            >
              Previous
            </UButton>
            <UButton
              variant="outline"
              size="sm"
              :disabled="!hasMore"
              @click="loadMore"
            >
              Load more
            </UButton>
          </div>
        </div>
      </UCard>
    </main>

    <!-- Delete Confirmation Modal -->
    <UModal v-model="showDeleteModal">
      <UCard>
        <template #header>
          <h3 class="text-lg font-semibold">Delete Trace</h3>
        </template>
        <p class="text-gray-600 dark:text-gray-400">
          Are you sure you want to delete this trace? This action can be undone within 30 days.
        </p>
        <template #footer>
          <div class="flex justify-end gap-2">
            <UButton variant="outline" @click="showDeleteModal = false">
              Cancel
            </UButton>
            <UButton color="red" @click="confirmDelete">
              Delete
            </UButton>
          </div>
        </template>
      </UCard>
    </UModal>
  </div>
</template>

<script setup lang="ts">
import type { Trace, TraceFilters } from '~/types'

const router = useRouter()
const { traces, loading, error, fetchTraces, deleteTrace } = useTraces()

// State
const searchQuery = ref('')
const currentPage = ref(1)
const pageSize = 50
const hasMore = ref(true)
const showDeleteModal = ref(false)
const traceToDelete = ref<Trace | null>(null)

const filters = ref({
  environment: undefined as string | undefined,
  has_error: '' as string,
  start_time: undefined as string | undefined,
  end_time: undefined as string | undefined,
  limit: pageSize,
  offset: 0,
})

const environmentOptions = [
  { label: 'All environments', value: undefined },
  { label: 'Production', value: 'production' },
  { label: 'Staging', value: 'staging' },
  { label: 'Development', value: 'development' },
]

const errorFilterOptions = [
  { label: 'All', value: '' },
  { label: 'Success only', value: 'false' },
  { label: 'Errors only', value: 'true' },
]

const columns = [
  { key: 'name', label: 'Name', sortable: true },
  { key: 'timestamp', label: 'Time', sortable: true },
  { key: 'environment', label: 'Environment' },
  { key: 'user_id', label: 'User' },
  { key: 'tags', label: 'Tags' },
  { key: 'actions', label: '' },
]

// Computed
const filteredTraces = computed(() => {
  let result = traces.value

  if (searchQuery.value) {
    const query = searchQuery.value.toLowerCase()
    result = result.filter(
      (t) =>
        t.name?.toLowerCase().includes(query) ||
        t.id.toLowerCase().includes(query) ||
        t.tags?.some((tag) => tag.toLowerCase().includes(query))
    )
  }

  return result
})

const hasActiveFilters = computed(() => {
  return (
    searchQuery.value ||
    filters.value.environment ||
    filters.value.has_error !== '' ||
    filters.value.start_time ||
    filters.value.end_time
  )
})

const dateRangeLabel = computed(() => {
  if (filters.value.start_time || filters.value.end_time) {
    return 'Custom range'
  }
  return 'All time'
})

// Methods
async function refreshTraces() {
  currentPage.value = 1
  await fetchTraces(filters.value)
}

async function applyFilters() {
  currentPage.value = 1
  await fetchTraces(filters.value)
}

function clearFilters() {
  searchQuery.value = ''
  filters.value = {
    environment: undefined,
    has_error: '',
    start_time: undefined,
    end_time: undefined,
    limit: pageSize,
    offset: 0,
  }
  refreshTraces()
}

async function loadMore() {
  filters.value.offset = (filters.value.offset || 0) + pageSize
  const more = await fetchTraces(filters.value)
  hasMore.value = more.length === pageSize
}

function handleRowSelect(row: Trace) {
  router.push(`/traces/${row.id}`)
}

function getRowActions(row: Trace) {
  return [
    [
      {
        label: 'View details',
        icon: 'i-heroicons-eye',
        click: () => router.push(`/traces/${row.id}`),
      },
      {
        label: 'Copy ID',
        icon: 'i-heroicons-clipboard',
        click: () => navigator.clipboard.writeText(row.id),
      },
    ],
    [
      {
        label: 'Delete',
        icon: 'i-heroicons-trash',
        click: () => {
          traceToDelete.value = row
          showDeleteModal.value = true
        },
      },
    ],
  ]
}

async function confirmDelete() {
  if (traceToDelete.value) {
    await deleteTrace(traceToDelete.value.id, 'user')
    showDeleteModal.value = false
    traceToDelete.value = null
  }
}

function formatTimestamp(timestamp: string | undefined): string {
  if (!timestamp) return '-'
  const date = new Date(timestamp)
  const now = new Date()
  const diff = now.getTime() - date.getTime()
  const seconds = Math.floor(diff / 1000)
  const minutes = Math.floor(seconds / 60)
  const hours = Math.floor(minutes / 60)

  if (seconds < 60) return `${seconds}s ago`
  if (minutes < 60) return `${minutes}m ago`
  if (hours < 24) return `${hours}h ago`
  return `${Math.floor(hours / 24)}d ago`
}

function formatDate(timestamp: string | undefined): string {
  if (!timestamp) return ''
  return new Date(timestamp).toLocaleString()
}

function isNew(timestamp: string | undefined): boolean {
  if (!timestamp) return false
  const date = new Date(timestamp)
  const now = new Date()
  const diff = now.getTime() - date.getTime()
  return diff < 60000 // Less than 1 minute
}

function getEnvironmentColor(env: string): 'red' | 'yellow' | 'blue' | 'gray' {
  switch (env.toLowerCase()) {
    case 'production':
      return 'red'
    case 'staging':
      return 'yellow'
    case 'development':
      return 'blue'
    default:
      return 'gray'
  }
}

// Fetch on mount
onMounted(() => {
  refreshTraces()
})
</script>

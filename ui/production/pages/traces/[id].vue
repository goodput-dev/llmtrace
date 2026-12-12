<template>
  <div class="min-h-screen bg-gray-50 dark:bg-gray-900">
    <DashboardNav />

    <main class="ml-64 p-8">
      <!-- Back button and header -->
      <div class="mb-6">
        <NuxtLink to="/traces" class="inline-flex items-center text-sm text-gray-500 hover:text-gray-700 dark:text-gray-400 dark:hover:text-gray-200">
          <UIcon name="i-heroicons-arrow-left" class="mr-1 h-4 w-4" />
          Back to traces
        </NuxtLink>
      </div>

      <div v-if="loading" class="flex justify-center py-12">
        <UIcon name="i-heroicons-arrow-path" class="h-8 w-8 animate-spin text-gray-400" />
      </div>

      <div v-else-if="error" class="py-12 text-center">
        <UIcon name="i-heroicons-exclamation-triangle" class="mx-auto h-12 w-12 text-red-400" />
        <p class="mt-4 text-gray-600 dark:text-gray-400">{{ error }}</p>
        <UButton class="mt-4" @click="loadData">Try again</UButton>
      </div>

      <div v-else-if="currentTrace">
        <!-- Trace Header -->
        <div class="mb-8 flex items-start justify-between">
          <div>
            <h1 class="text-3xl font-bold text-gray-900 dark:text-white">
              {{ currentTrace.name || 'Unnamed Trace' }}
            </h1>
            <p class="mt-2 font-mono text-sm text-gray-500">{{ currentTrace.id }}</p>
            <div class="mt-3 flex items-center gap-3">
              <UBadge
                v-if="currentTrace.environment"
                :color="getEnvironmentColor(currentTrace.environment)"
                variant="subtle"
              >
                {{ currentTrace.environment }}
              </UBadge>
              <span class="text-sm text-gray-500">
                {{ formatDate(currentTrace.timestamp) }}
              </span>
              <UBadge
                v-for="tag in currentTrace.tags || []"
                :key="tag"
                color="gray"
                variant="subtle"
                size="xs"
              >
                {{ tag }}
              </UBadge>
            </div>
          </div>
          <div class="flex gap-2">
            <UButton variant="outline" icon="i-heroicons-clipboard" @click="copyTraceId">
              Copy ID
            </UButton>
            <UDropdown :items="traceActions">
              <UButton variant="outline" icon="i-heroicons-ellipsis-horizontal" />
            </UDropdown>
          </div>
        </div>

        <!-- Metrics Row -->
        <div class="mb-8 grid gap-4 md:grid-cols-4">
          <UCard>
            <div class="text-center">
              <p class="text-sm text-gray-500">Duration</p>
              <p class="text-2xl font-bold">{{ formatDuration(totalDuration) }}</p>
            </div>
          </UCard>
          <UCard>
            <div class="text-center">
              <p class="text-sm text-gray-500">Observations</p>
              <p class="text-2xl font-bold">{{ observations.length }}</p>
            </div>
          </UCard>
          <UCard>
            <div class="text-center">
              <p class="text-sm text-gray-500">Total Tokens</p>
              <p class="text-2xl font-bold">{{ formatNumber(totalTokens) }}</p>
            </div>
          </UCard>
          <UCard>
            <div class="text-center">
              <p class="text-sm text-gray-500">Total Cost</p>
              <p class="text-2xl font-bold">{{ formatCost(totalCost) }}</p>
            </div>
          </UCard>
        </div>

        <!-- Main Content -->
        <div class="grid gap-6 lg:grid-cols-2">
          <!-- Observation Tree -->
          <UCard>
            <template #header>
              <div class="flex items-center justify-between">
                <h2 class="text-lg font-semibold">Observations</h2>
                <UButton
                  variant="ghost"
                  size="xs"
                  :icon="allExpanded ? 'i-heroicons-minus' : 'i-heroicons-plus'"
                  @click="toggleAllExpanded"
                >
                  {{ allExpanded ? 'Collapse' : 'Expand' }} all
                </UButton>
              </div>
            </template>

            <div v-if="observations.length === 0" class="py-8 text-center text-gray-500">
              No observations recorded
            </div>

            <div v-else class="space-y-2">
              <ObservationNode
                v-for="obs in rootObservations"
                :key="obs.id"
                :observation="obs"
                :all-observations="observations"
                :selected-id="selectedObservationId"
                :depth="0"
                @select="selectObservation"
              />
            </div>
          </UCard>

          <!-- Selected Observation Details -->
          <UCard>
            <template #header>
              <h2 class="text-lg font-semibold">Details</h2>
            </template>

            <div v-if="!selectedObservation" class="py-8 text-center text-gray-500">
              Select an observation to view details
            </div>

            <div v-else class="space-y-6">
              <!-- Observation Header -->
              <div>
                <div class="flex items-center gap-2">
                  <UBadge :color="getTypeColor(selectedObservation.observation_type)">
                    {{ selectedObservation.observation_type }}
                  </UBadge>
                  <UBadge
                    v-if="selectedObservation.level === 'ERROR'"
                    color="red"
                    variant="subtle"
                  >
                    ERROR
                  </UBadge>
                </div>
                <h3 class="mt-2 text-xl font-semibold">
                  {{ selectedObservation.name || 'Unnamed' }}
                </h3>
                <p class="mt-1 font-mono text-xs text-gray-500">{{ selectedObservation.id }}</p>
              </div>

              <!-- Model Info -->
              <div v-if="selectedObservation.model">
                <h4 class="text-sm font-medium text-gray-500">Model</h4>
                <p class="mt-1">{{ selectedObservation.model }}</p>
              </div>

              <!-- Timing -->
              <div class="grid grid-cols-2 gap-4">
                <div>
                  <h4 class="text-sm font-medium text-gray-500">Latency</h4>
                  <p class="mt-1">{{ formatDuration(selectedObservation.latency) }}</p>
                </div>
                <div v-if="selectedObservation.time_to_first_token">
                  <h4 class="text-sm font-medium text-gray-500">TTFT</h4>
                  <p class="mt-1">{{ formatDuration(selectedObservation.time_to_first_token) }}</p>
                </div>
              </div>

              <!-- Usage -->
              <div v-if="selectedObservation.total_usage > 0">
                <h4 class="text-sm font-medium text-gray-500">Token Usage</h4>
                <div class="mt-2 grid grid-cols-3 gap-4">
                  <div>
                    <p class="text-xs text-gray-400">Input</p>
                    <p class="font-mono">{{ formatNumber(selectedObservation.input_usage) }}</p>
                  </div>
                  <div>
                    <p class="text-xs text-gray-400">Output</p>
                    <p class="font-mono">{{ formatNumber(selectedObservation.output_usage) }}</p>
                  </div>
                  <div>
                    <p class="text-xs text-gray-400">Total</p>
                    <p class="font-mono font-medium">{{ formatNumber(selectedObservation.total_usage) }}</p>
                  </div>
                </div>
              </div>

              <!-- Cost -->
              <div v-if="selectedObservation.total_cost">
                <h4 class="text-sm font-medium text-gray-500">Cost</h4>
                <p class="mt-1 text-lg font-medium">{{ formatCost(selectedObservation.total_cost) }}</p>
              </div>

              <!-- Input/Output Tabs -->
              <UTabs :items="ioTabs">
                <template #item="{ item }">
                  <div class="mt-2">
                    <pre
                      v-if="item.content"
                      class="max-h-64 overflow-auto rounded-md bg-gray-900 p-4 text-sm text-gray-100"
                    >{{ formatJson(item.content) }}</pre>
                    <p v-else class="text-gray-500">No {{ item.label.toLowerCase() }} data</p>
                  </div>
                </template>
              </UTabs>

              <!-- Metadata -->
              <div v-if="Object.keys(selectedObservation.metadata || {}).length > 0">
                <h4 class="text-sm font-medium text-gray-500">Metadata</h4>
                <pre class="mt-2 max-h-48 overflow-auto rounded-md bg-gray-100 p-3 text-xs dark:bg-gray-800">{{ formatJson(selectedObservation.metadata) }}</pre>
              </div>

              <!-- Error Message -->
              <div v-if="selectedObservation.status_message" class="rounded-md bg-red-50 p-4 dark:bg-red-900/20">
                <h4 class="text-sm font-medium text-red-800 dark:text-red-200">Error</h4>
                <p class="mt-1 text-sm text-red-700 dark:text-red-300">{{ selectedObservation.status_message }}</p>
              </div>
            </div>
          </UCard>
        </div>

        <!-- Raw Trace Data -->
        <UCard class="mt-6">
          <template #header>
            <div class="flex items-center justify-between">
              <h2 class="text-lg font-semibold">Raw Data</h2>
              <UButton variant="ghost" size="xs" icon="i-heroicons-clipboard" @click="copyTraceJson">
                Copy JSON
              </UButton>
            </div>
          </template>
          <pre class="max-h-64 overflow-auto rounded-md bg-gray-900 p-4 text-sm text-gray-100">{{ formatJson(currentTrace) }}</pre>
        </UCard>
      </div>
    </main>
  </div>
</template>

<script setup lang="ts">
import type { Trace, Observation } from '~/types'

const route = useRoute()
const traceId = route.params.id as string

const { currentTrace, observations, loading, error, fetchTrace, fetchObservations } = useTraces()

const selectedObservationId = ref<string | null>(null)
const allExpanded = ref(true)

// Computed
const selectedObservation = computed(() => {
  if (!selectedObservationId.value) return null
  return observations.value.find((o) => o.id === selectedObservationId.value)
})

const rootObservations = computed(() => {
  return observations.value.filter((o) => !o.parent_observation_id)
})

const totalDuration = computed(() => {
  if (observations.value.length === 0) return 0
  return observations.value.reduce((sum, o) => sum + (o.latency || 0), 0)
})

const totalTokens = computed(() => {
  return observations.value.reduce((sum, o) => sum + (o.total_usage || 0), 0)
})

const totalCost = computed(() => {
  return observations.value.reduce((sum, o) => sum + (o.total_cost || 0), 0)
})

const ioTabs = computed(() => [
  {
    label: 'Input',
    content: selectedObservation.value?.input,
  },
  {
    label: 'Output',
    content: selectedObservation.value?.output,
  },
])

const traceActions = [
  [
    {
      label: 'Export JSON',
      icon: 'i-heroicons-arrow-down-tray',
      click: () => exportTrace(),
    },
  ],
  [
    {
      label: 'Delete trace',
      icon: 'i-heroicons-trash',
      click: () => deleteCurrentTrace(),
    },
  ],
]

// Methods
async function loadData() {
  await fetchTrace(traceId)
  await fetchObservations(traceId)
}

function selectObservation(id: string) {
  selectedObservationId.value = id
}

function toggleAllExpanded() {
  allExpanded.value = !allExpanded.value
}

function copyTraceId() {
  navigator.clipboard.writeText(traceId)
}

function copyTraceJson() {
  navigator.clipboard.writeText(JSON.stringify(currentTrace.value, null, 2))
}

function exportTrace() {
  const data = {
    trace: currentTrace.value,
    observations: observations.value,
  }
  const blob = new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' })
  const url = URL.createObjectURL(blob)
  const a = document.createElement('a')
  a.href = url
  a.download = `trace-${traceId}.json`
  a.click()
  URL.revokeObjectURL(url)
}

function deleteCurrentTrace() {
  // TODO: Implement delete with confirmation
  console.log('Delete trace:', traceId)
}

function formatDate(timestamp: string | undefined): string {
  if (!timestamp) return '-'
  return new Date(timestamp).toLocaleString()
}

function formatDuration(seconds: number | undefined): string {
  if (!seconds) return '-'
  if (seconds >= 1) return `${seconds.toFixed(2)}s`
  return `${(seconds * 1000).toFixed(0)}ms`
}

function formatNumber(num: number): string {
  if (num >= 1000000) return `${(num / 1000000).toFixed(1)}M`
  if (num >= 1000) return `${(num / 1000).toFixed(1)}K`
  return num.toString()
}

function formatCost(usd: number | undefined): string {
  if (!usd) return '$0.00'
  if (usd >= 1) return `$${usd.toFixed(2)}`
  return `$${usd.toFixed(4)}`
}

function formatJson(data: any): string {
  if (!data) return ''
  try {
    return JSON.stringify(data, null, 2)
  } catch {
    return String(data)
  }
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

function getTypeColor(type: string): 'purple' | 'blue' | 'green' | 'gray' {
  switch (type?.toUpperCase()) {
    case 'GENERATION':
      return 'purple'
    case 'SPAN':
      return 'blue'
    case 'EVENT':
      return 'green'
    default:
      return 'gray'
  }
}

// Fetch on mount
onMounted(() => {
  loadData()
})
</script>

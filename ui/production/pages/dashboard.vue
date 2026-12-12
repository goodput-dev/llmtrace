<template>
  <div class="min-h-screen bg-gray-50 dark:bg-gray-900">
    <DashboardNav />

    <main class="ml-64 p-8">
      <div class="mb-8 flex items-center justify-between">
        <div>
          <h1 class="text-3xl font-bold text-gray-900 dark:text-white">
            Dashboard
          </h1>
          <p class="mt-2 text-gray-600 dark:text-gray-400">
            LLMTrace Production Observability
          </p>
        </div>
        <UButton
          icon="i-heroicons-arrow-path"
          :loading="metricsLoading"
          @click="refreshData"
        >
          Refresh
        </UButton>
      </div>

      <!-- Metrics Cards -->
      <div class="grid gap-6 md:grid-cols-2 lg:grid-cols-4">
        <UCard>
          <div class="space-y-2">
            <p class="text-sm font-medium text-gray-500 dark:text-gray-400">
              Total Traces
            </p>
            <p class="text-3xl font-bold text-gray-900 dark:text-white">
              {{ formatNumber(metrics.total_traces) }}
            </p>
            <p class="text-xs text-green-600">
              {{ metrics.traces_today }} today
            </p>
          </div>
        </UCard>

        <UCard>
          <div class="space-y-2">
            <p class="text-sm font-medium text-gray-500 dark:text-gray-400">
              Avg Latency
            </p>
            <p class="text-3xl font-bold text-gray-900 dark:text-white">
              {{ formatLatency(metrics.avg_latency_ms) }}
            </p>
          </div>
        </UCard>

        <UCard>
          <div class="space-y-2">
            <p class="text-sm font-medium text-gray-500 dark:text-gray-400">
              Total Cost
            </p>
            <p class="text-3xl font-bold text-gray-900 dark:text-white">
              {{ formatCost(metrics.total_cost_usd) }}
            </p>
            <p class="text-xs text-blue-600">
              {{ formatCost(metrics.cost_today_usd) }} today
            </p>
          </div>
        </UCard>

        <UCard>
          <div class="space-y-2">
            <p class="text-sm font-medium text-gray-500 dark:text-gray-400">
              Error Rate
            </p>
            <p
              class="text-3xl font-bold"
              :class="metrics.error_rate > 5 ? 'text-red-600' : 'text-gray-900 dark:text-white'"
            >
              {{ metrics.error_rate.toFixed(1) }}%
            </p>
          </div>
        </UCard>
      </div>

      <!-- Recent Traces -->
      <UCard class="mt-8">
        <template #header>
          <div class="flex items-center justify-between">
            <h2 class="text-xl font-semibold text-gray-900 dark:text-white">
              Recent Traces
            </h2>
            <NuxtLink to="/traces">
              <UButton variant="ghost" size="sm">
                View all
              </UButton>
            </NuxtLink>
          </div>
        </template>

        <div v-if="tracesLoading" class="flex justify-center py-8">
          <UIcon name="i-heroicons-arrow-path" class="h-8 w-8 animate-spin text-gray-400" />
        </div>

        <div v-else-if="recentTraces.length === 0" class="py-8 text-center text-gray-500">
          No traces yet. Start sending traces to see them here.
        </div>

        <UTable
          v-else
          :rows="recentTraces"
          :columns="traceColumns"
          :ui="{ td: { base: 'max-w-xs truncate' } }"
        >
          <template #name-data="{ row }">
            <NuxtLink
              :to="`/traces/${row.id}`"
              class="font-medium text-blue-600 hover:underline dark:text-blue-400"
            >
              {{ row.name || row.id.substring(0, 8) }}
            </NuxtLink>
          </template>

          <template #timestamp-data="{ row }">
            <span class="text-sm text-gray-500">
              {{ formatTimestamp(row.timestamp) }}
            </span>
          </template>

          <template #environment-data="{ row }">
            <UBadge
              v-if="row.environment"
              :color="row.environment === 'production' ? 'red' : 'blue'"
              variant="subtle"
            >
              {{ row.environment }}
            </UBadge>
          </template>

          <template #tags-data="{ row }">
            <div class="flex gap-1">
              <UBadge
                v-for="tag in (row.tags || []).slice(0, 2)"
                :key="tag"
                color="gray"
                variant="subtle"
                size="xs"
              >
                {{ tag }}
              </UBadge>
              <span v-if="(row.tags || []).length > 2" class="text-xs text-gray-400">
                +{{ row.tags.length - 2 }}
              </span>
            </div>
          </template>
        </UTable>
      </UCard>

      <!-- Quick Start -->
      <UCard class="mt-8">
        <template #header>
          <h2 class="text-xl font-semibold text-gray-900 dark:text-white">
            Quick Start
          </h2>
        </template>

        <div class="space-y-4">
          <p class="text-gray-600 dark:text-gray-400">
            Instrument your LLM application to start collecting traces:
          </p>

          <UTabs :items="quickStartTabs">
            <template #item="{ item }">
              <pre class="overflow-x-auto rounded-md bg-gray-900 p-4 text-sm text-green-400">{{ item.code }}</pre>
            </template>
          </UTabs>
        </div>
      </UCard>
    </main>
  </div>
</template>

<script setup lang="ts">
import type { Trace } from '~/types'

const { metrics, loading: metricsLoading, fetchMetrics } = useDashboardMetrics()
const { traces: allTraces, loading: tracesLoading, fetchTraces } = useTraces()

const recentTraces = computed(() => allTraces.value.slice(0, 10))

const traceColumns = [
  { key: 'name', label: 'Name' },
  { key: 'timestamp', label: 'Time' },
  { key: 'environment', label: 'Environment' },
  { key: 'tags', label: 'Tags' },
]

const quickStartTabs = [
  {
    label: 'Python',
    code: `from llmtrace import trace, generation

@trace(name="my-agent")
def run_agent(prompt: str):
    @generation(model="gpt-4")
    def call_llm(input: str):
        return openai.chat.completions.create(
            model="gpt-4",
            messages=[{"role": "user", "content": input}]
        )
    return call_llm(prompt)`,
  },
  {
    label: 'TypeScript',
    code: `import { LLMTraceClient } from '@llmtrace/client';

const client = new LLMTraceClient({
  baseUrl: 'http://localhost:8080'
});

// Traces are automatically captured
const result = await openai.chat.completions.create({
  model: 'gpt-4',
  messages: [{ role: 'user', content: 'Hello!' }]
});`,
  },
  {
    label: 'CLI',
    code: `# Start local collector
llmtrace local --ui-port 8080

# Or connect to cloud
llmtrace agent \\
  --forward tcp://cloud.llmtrace.io:9001 \\
  --api-key YOUR_API_KEY`,
  },
]

function formatNumber(num: number): string {
  if (num >= 1000000) return `${(num / 1000000).toFixed(1)}M`
  if (num >= 1000) return `${(num / 1000).toFixed(1)}K`
  return num.toString()
}

function formatLatency(ms: number): string {
  if (ms >= 1000) return `${(ms / 1000).toFixed(2)}s`
  return `${ms.toFixed(0)}ms`
}

function formatCost(usd: number): string {
  if (usd >= 1000) return `$${(usd / 1000).toFixed(2)}K`
  if (usd >= 1) return `$${usd.toFixed(2)}`
  return `$${usd.toFixed(4)}`
}

function formatTimestamp(timestamp: string | undefined): string {
  if (!timestamp) return '-'
  const date = new Date(timestamp)
  const now = new Date()
  const diff = now.getTime() - date.getTime()
  const seconds = Math.floor(diff / 1000)
  const minutes = Math.floor(seconds / 60)
  const hours = Math.floor(minutes / 60)
  const days = Math.floor(hours / 24)

  if (seconds < 60) return `${seconds}s ago`
  if (minutes < 60) return `${minutes}m ago`
  if (hours < 24) return `${hours}h ago`
  if (days < 7) return `${days}d ago`
  return date.toLocaleDateString()
}

async function refreshData() {
  await Promise.all([fetchMetrics(), fetchTraces({ limit: 10 })])
}

// Fetch data on mount
onMounted(() => {
  refreshData()
})
</script>

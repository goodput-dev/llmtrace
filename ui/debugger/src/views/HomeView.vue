<template>
  <div class="container mx-auto px-4 py-8">
    <div class="max-w-4xl mx-auto">
      <h1 class="text-4xl font-bold mb-4 text-gray-100">LLMTrace Debugger</h1>
      <p class="text-xl text-gray-400 mb-8">
        Monitor and debug your LLM applications with real-time trace visualization
      </p>

      <div class="grid grid-cols-1 md:grid-cols-2 gap-6">
        <RouterLink
          to="/traces"
          class="block p-6 bg-dark-surface rounded-lg border border-dark-border hover:border-blue-500 transition-colors"
        >
          <h2 class="text-2xl font-semibold mb-2 text-gray-100">View Traces</h2>
          <p class="text-gray-400">
            Browse and search through all recorded LLM traces
          </p>
        </RouterLink>

        <RouterLink
          to="/live"
          class="block p-6 bg-dark-surface rounded-lg border border-dark-border hover:border-green-500 transition-colors"
        >
          <h2 class="text-2xl font-semibold mb-2 text-gray-100">Live Tail</h2>
          <p class="text-gray-400">Real-time trace and observation streaming</p>
        </RouterLink>
      </div>

      <div class="mt-8 p-6 bg-dark-surface rounded-lg border border-dark-border">
        <h3 class="text-xl font-semibold mb-4 text-gray-100">Quick Stats</h3>
        <div class="grid grid-cols-2 md:grid-cols-4 gap-4">
          <div class="text-center">
            <div class="text-3xl font-bold text-blue-400">{{ stats.total }}</div>
            <div class="text-sm text-gray-400">Total Traces</div>
          </div>
          <div class="text-center">
            <div class="text-3xl font-bold text-green-400">{{ stats.successful }}</div>
            <div class="text-sm text-gray-400">Successful</div>
          </div>
          <div class="text-center">
            <div class="text-3xl font-bold text-red-400">{{ stats.errors }}</div>
            <div class="text-sm text-gray-400">Errors</div>
          </div>
          <div class="text-center">
            <div class="text-3xl font-bold text-yellow-400">{{ formatCost(stats.totalCost) }}</div>
            <div class="text-sm text-gray-400">Total Cost</div>
          </div>
        </div>
      </div>

      <!-- Analytics Charts -->
      <div v-if="chartData.byEnvironment.length > 0" class="mt-8 grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-6">
        <SimpleBarChart
          title="Traces by Environment"
          :data="chartData.byEnvironment"
          color="blue"
          :show-values="true"
        />

        <SimpleBarChart
          v-if="chartData.costByDay.length > 0"
          title="Cost Trend (Last 7 Days)"
          :data="chartData.costByDay"
          color="orange"
          :value-formatter="formatCost"
          :show-values="true"
        />

        <SimpleBarChart
          v-if="chartData.tokensByDay.length > 0"
          title="Token Usage (Last 7 Days)"
          :data="chartData.tokensByDay"
          color="purple"
          :value-formatter="formatTokens"
          :show-values="true"
        />
      </div>

      <!-- Performance Analytics -->
      <div v-if="latencyData.length > 0" class="mt-8">
        <h3 class="text-2xl font-semibold mb-4 text-gray-100">Performance Analytics</h3>
        <div class="grid grid-cols-1 gap-6">
          <PerformanceMetrics
            title="Trace Latency Performance"
            :latencies="latencyData"
            :show-distribution="true"
          />

          <SlowestTraces
            title="Slowest Traces"
            :traces="traces"
            :default-limit="10"
            @trace-click="navigateToTrace"
          />
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { RouterLink, useRouter } from 'vue-router'
import { ref, onMounted, computed } from 'vue'
import { useTracesStore } from '@/stores/traces'
import { storeToRefs } from 'pinia'
import SimpleBarChart from '@/components/SimpleBarChart.vue'
import PerformanceMetrics from '@/components/PerformanceMetrics.vue'
import SlowestTraces from '@/components/SlowestTraces.vue'
import { formatCost as formatCostUtil, formatTokens as formatTokensUtil } from '@/utils/formatters'

const router = useRouter()
const tracesStore = useTracesStore()
const { traces } = storeToRefs(tracesStore)

const stats = ref({
  total: 0,
  successful: 0,
  errors: 0,
  totalCost: 0
})

const chartData = computed(() => {
  // Group traces by environment
  const byEnvironment: Record<string, number> = {}
  const costByDay: Record<string, number> = {}
  const tokensByDay: Record<string, number> = {}

  traces.value.forEach(trace => {
    // Count by environment
    const env = trace.environment || 'unknown'
    byEnvironment[env] = (byEnvironment[env] || 0) + 1

    // Group by day for trends (last 7 days)
    if (trace.created_at) {
      const date = new Date(trace.created_at)
      const dayKey = date.toLocaleDateString('en-US', { month: 'short', day: 'numeric' })

      // Cost trend (placeholder - would need observation data)
      costByDay[dayKey] = (costByDay[dayKey] || 0)

      // Tokens trend (placeholder)
      tokensByDay[dayKey] = (tokensByDay[dayKey] || 0)
    }
  })

  return {
    byEnvironment: Object.entries(byEnvironment).map(([label, value]) => ({ label, value })),
    costByDay: Object.entries(costByDay).slice(-7).map(([label, value]) => ({ label, value })),
    tokensByDay: Object.entries(tokensByDay).slice(-7).map(([label, value]) => ({ label, value }))
  }
})

function formatCost(value: number): string {
  return formatCostUtil(value)
}

function formatTokens(value: number): string {
  return formatTokensUtil(value)
}

// Latency data for performance analytics
const latencyData = computed(() => {
  return traces.value
    .filter(trace => trace.duration && trace.duration > 0)
    .map(trace => trace.duration!)
})

function navigateToTrace(trace: any) {
  router.push(`/trace/${trace.id}`)
}

onMounted(async () => {
  // Fetch traces to calculate stats
  await tracesStore.fetchTraces({ limit: 100 })

  stats.value.total = traces.value.length
  stats.value.successful = traces.value.length
  stats.value.errors = 0
  stats.value.totalCost = 0
})
</script>

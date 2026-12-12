<template>
  <div class="observation-node">
    <div
      :class="[
        'flex cursor-pointer items-center gap-2 rounded-md px-2 py-1.5 transition-colors',
        isSelected ? 'bg-blue-50 dark:bg-blue-900/20' : 'hover:bg-gray-50 dark:hover:bg-gray-800',
        hasError && 'border-l-2 border-red-500',
      ]"
      :style="{ paddingLeft: `${depth * 16 + 8}px` }"
      @click="handleClick"
    >
      <!-- Expand/Collapse -->
      <button
        v-if="hasChildren"
        class="flex h-4 w-4 items-center justify-center text-gray-400 hover:text-gray-600"
        @click.stop="toggleExpanded"
      >
        <UIcon
          :name="expanded ? 'i-heroicons-chevron-down' : 'i-heroicons-chevron-right'"
          class="h-3 w-3"
        />
      </button>
      <span v-else class="w-4" />

      <!-- Type Badge -->
      <UBadge
        :color="getTypeColor(observation.observation_type)"
        variant="subtle"
        size="xs"
      >
        {{ getTypeLabel(observation.observation_type) }}
      </UBadge>

      <!-- Name -->
      <span class="flex-1 truncate text-sm font-medium">
        {{ observation.name || 'Unnamed' }}
      </span>

      <!-- Status Indicators -->
      <UBadge v-if="hasError" color="red" variant="subtle" size="xs">
        ERROR
      </UBadge>

      <!-- Latency -->
      <span class="text-xs text-gray-500">
        {{ formatDuration(observation.latency) }}
      </span>

      <!-- Cost (if any) -->
      <span v-if="observation.total_cost" class="text-xs text-gray-500">
        {{ formatCost(observation.total_cost) }}
      </span>
    </div>

    <!-- Children -->
    <div v-if="expanded && hasChildren">
      <ObservationNode
        v-for="child in children"
        :key="child.id"
        :observation="child"
        :all-observations="allObservations"
        :selected-id="selectedId"
        :depth="depth + 1"
        @select="$emit('select', $event)"
      />
    </div>
  </div>
</template>

<script setup lang="ts">
import type { Observation } from '~/types'

const props = defineProps<{
  observation: Observation
  allObservations: Observation[]
  selectedId: string | null
  depth: number
}>()

const emit = defineEmits<{
  select: [id: string]
}>()

const expanded = ref(true)

const isSelected = computed(() => props.selectedId === props.observation.id)

const hasError = computed(() => props.observation.level === 'ERROR')

const children = computed(() => {
  return props.allObservations.filter(
    (o) => o.parent_observation_id === props.observation.id
  )
})

const hasChildren = computed(() => children.value.length > 0)

function handleClick() {
  emit('select', props.observation.id)
}

function toggleExpanded() {
  expanded.value = !expanded.value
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

function getTypeLabel(type: string): string {
  switch (type?.toUpperCase()) {
    case 'GENERATION':
      return 'GEN'
    case 'SPAN':
      return 'SPAN'
    case 'EVENT':
      return 'EVT'
    default:
      return type?.substring(0, 3).toUpperCase() || '?'
  }
}

function formatDuration(seconds: number | undefined): string {
  if (!seconds) return '-'
  if (seconds >= 1) return `${seconds.toFixed(2)}s`
  return `${(seconds * 1000).toFixed(0)}ms`
}

function formatCost(usd: number | undefined): string {
  if (!usd) return ''
  if (usd >= 0.01) return `$${usd.toFixed(2)}`
  return `$${usd.toFixed(4)}`
}
</script>

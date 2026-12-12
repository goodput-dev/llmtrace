<template>
  <Teleport to="body">
    <Transition name="command-palette">
      <div v-if="isOpen" class="command-palette-overlay" @click="close">
        <div class="command-palette" @click.stop>
          <div class="command-palette-header">
            <svg class="search-icon" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z"></path>
            </svg>
            <input
              ref="searchInput"
              v-model="searchQuery"
              type="text"
              placeholder="Type a command or search..."
              class="command-input"
              @keydown.down.prevent="selectNext"
              @keydown.up.prevent="selectPrevious"
              @keydown.enter.prevent="executeSelected"
              @keydown.esc="close"
            />
            <kbd class="shortcut-hint">Esc</kbd>
          </div>

          <div class="command-list" ref="commandListRef">
            <div
              v-for="(command, index) in filteredCommands"
              :key="command.id"
              :class="['command-item', { selected: selectedIndex === index }]"
              @click="executeCommand(command)"
              @mouseenter="selectedIndex = index"
            >
              <div class="command-icon">
                <component :is="command.icon" />
              </div>
              <div class="command-info">
                <div class="command-name">{{ command.name }}</div>
                <div class="command-description">{{ command.description }}</div>
              </div>
              <kbd v-if="command.shortcut" class="command-shortcut">{{ command.shortcut }}</kbd>
            </div>

            <div v-if="filteredCommands.length === 0" class="no-results">
              <p>No commands found for "{{ searchQuery }}"</p>
            </div>
          </div>

          <div class="command-palette-footer">
            <span class="footer-hint">
              <kbd>↑</kbd><kbd>↓</kbd> Navigate · <kbd>Enter</kbd> Execute · <kbd>Esc</kbd> Close
            </span>
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<script setup lang="ts">
import { ref, computed, watch, nextTick, h } from 'vue'
import type { Trace } from '../composables/useTraces'

interface Command {
  id: string
  name: string
  description: string
  icon: any
  action: () => void
  shortcut?: string
  category?: string
}

interface Props {
  isOpen: boolean
  traces: Trace[]
  onRefresh: () => void
  onClearFilters: () => void
  onNavigateToTrace: (traceId: string) => void
  onFilterEnvironment: (env: string) => void
  onExportJSON?: () => void
  onExportCSV?: () => void
}

const props = defineProps<Props>()
const emit = defineEmits<{
  close: []
}>()

const searchQuery = ref('')
const selectedIndex = ref(0)
const searchInput = ref<HTMLInputElement>()
const commandListRef = ref<HTMLElement>()

// Icon components
const RefreshIcon = () => h('svg', { fill: 'none', stroke: 'currentColor', viewBox: '0 0 24 24', class: 'icon' }, [
  h('path', { 'stroke-linecap': 'round', 'stroke-linejoin': 'round', 'stroke-width': '2', d: 'M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15' })
])

const FilterIcon = () => h('svg', { fill: 'none', stroke: 'currentColor', viewBox: '0 0 24 24', class: 'icon' }, [
  h('path', { 'stroke-linecap': 'round', 'stroke-linejoin': 'round', 'stroke-width': '2', d: 'M3 4a1 1 0 011-1h16a1 1 0 011 1v2.586a1 1 0 01-.293.707l-6.414 6.414a1 1 0 00-.293.707V17l-4 4v-6.586a1 1 0 00-.293-.707L3.293 7.293A1 1 0 013 6.586V4z' })
])

const TraceIcon = () => h('svg', { fill: 'none', stroke: 'currentColor', viewBox: '0 0 24 24', class: 'icon' }, [
  h('path', { 'stroke-linecap': 'round', 'stroke-linejoin': 'round', 'stroke-width': '2', d: 'M13 10V3L4 14h7v7l9-11h-7z' })
])

const DownloadIcon = () => h('svg', { fill: 'none', stroke: 'currentColor', viewBox: '0 0 24 24', class: 'icon' }, [
  h('path', { 'stroke-linecap': 'round', 'stroke-linejoin': 'round', 'stroke-width': '2', d: 'M4 16v1a3 3 0 003 3h10a3 3 0 003-3v-1m-4-4l-4 4m0 0l-4-4m4 4V4' })
])

const ClearIcon = () => h('svg', { fill: 'none', stroke: 'currentColor', viewBox: '0 0 24 24', class: 'icon' }, [
  h('path', { 'stroke-linecap': 'round', 'stroke-linejoin': 'round', 'stroke-width': '2', d: 'M6 18L18 6M6 6l12 12' })
])

// Build command list
const commands = computed<Command[]>(() => {
  const baseCommands: Command[] = [
    {
      id: 'refresh',
      name: 'Refresh Traces',
      description: 'Reload all traces from the server',
      icon: RefreshIcon,
      action: () => {
        props.onRefresh()
        close()
      },
      shortcut: 'r',
      category: 'Actions'
    },
    {
      id: 'clear-filters',
      name: 'Clear All Filters',
      description: 'Reset search and filters',
      icon: ClearIcon,
      action: () => {
        props.onClearFilters()
        close()
      },
      shortcut: 'c',
      category: 'Actions'
    },
    {
      id: 'filter-dev',
      name: 'Filter: Development',
      description: 'Show only development environment traces',
      icon: FilterIcon,
      action: () => {
        props.onFilterEnvironment('development')
        close()
      },
      category: 'Filters'
    },
    {
      id: 'filter-staging',
      name: 'Filter: Staging',
      description: 'Show only staging environment traces',
      icon: FilterIcon,
      action: () => {
        props.onFilterEnvironment('staging')
        close()
      },
      category: 'Filters'
    },
    {
      id: 'filter-prod',
      name: 'Filter: Production',
      description: 'Show only production environment traces',
      icon: FilterIcon,
      action: () => {
        props.onFilterEnvironment('production')
        close()
      },
      category: 'Filters'
    }
  ]

  // Add export commands if available
  if (props.onExportJSON) {
    baseCommands.push({
      id: 'export-json',
      name: 'Export as JSON',
      description: 'Download traces as JSON file',
      icon: DownloadIcon,
      action: () => {
        props.onExportJSON?.()
        close()
      },
      category: 'Export'
    })
  }

  if (props.onExportCSV) {
    baseCommands.push({
      id: 'export-csv',
      name: 'Export as CSV',
      description: 'Download traces as CSV file',
      icon: DownloadIcon,
      action: () => {
        props.onExportCSV?.()
        close()
      },
      category: 'Export'
    })
  }

  // Add trace navigation commands
  const traceCommands: Command[] = props.traces.slice(0, 10).map(trace => ({
    id: `trace-${trace.id}`,
    name: trace.name || trace.id.substring(0, 8),
    description: `Go to trace · ${trace.environment || 'unknown'}`,
    icon: TraceIcon,
    action: () => {
      props.onNavigateToTrace(trace.id)
      close()
    },
    category: 'Traces'
  }))

  return [...baseCommands, ...traceCommands]
})

// Filter commands based on search query
const filteredCommands = computed(() => {
  if (!searchQuery.value) {
    return commands.value
  }

  const query = searchQuery.value.toLowerCase()
  return commands.value.filter(cmd =>
    cmd.name.toLowerCase().includes(query) ||
    cmd.description.toLowerCase().includes(query) ||
    cmd.category?.toLowerCase().includes(query)
  )
})

function selectNext() {
  if (selectedIndex.value < filteredCommands.value.length - 1) {
    selectedIndex.value++
    scrollToSelected()
  }
}

function selectPrevious() {
  if (selectedIndex.value > 0) {
    selectedIndex.value--
    scrollToSelected()
  }
}

function scrollToSelected() {
  nextTick(() => {
    const items = commandListRef.value?.querySelectorAll('.command-item')
    if (items && items[selectedIndex.value]) {
      items[selectedIndex.value].scrollIntoView({ block: 'nearest', behavior: 'smooth' })
    }
  })
}

function executeSelected() {
  const command = filteredCommands.value[selectedIndex.value]
  if (command) {
    executeCommand(command)
  }
}

function executeCommand(command: Command) {
  command.action()
}

function close() {
  emit('close')
  searchQuery.value = ''
  selectedIndex.value = 0
}

// Focus input when opened
watch(() => props.isOpen, (isOpen) => {
  if (isOpen) {
    nextTick(() => {
      searchInput.value?.focus()
    })
  }
})

// Reset selection when search changes
watch(searchQuery, () => {
  selectedIndex.value = 0
})
</script>

<style scoped>
@import url('https://fonts.googleapis.com/css2?family=Fira+Code:wght@400;500;600;700&display=swap');

.command-palette-overlay {
  position: fixed;
  top: 0;
  left: 0;
  right: 0;
  bottom: 0;
  background-color: rgba(10, 14, 20, 0.85);
  backdrop-filter: blur(8px);
  z-index: 9999;
  display: flex;
  align-items: flex-start;
  justify-content: center;
  padding-top: 15vh;
  font-family: 'Fira Code', monospace;
}

.command-palette {
  width: 100%;
  max-width: 640px;
  background-color: #0d1117;
  border-radius: 4px;
  box-shadow: 0 25px 50px -12px rgba(0, 0, 0, 0.8), 0 0 0 1px #00d4aa50;
  border: 1px solid #1c2128;
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

.command-palette-header {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  padding: 1rem 1.25rem;
  border-bottom: 1px solid #1c2128;
}

.search-icon {
  width: 1.25rem;
  height: 1.25rem;
  color: #00d4aa;
  flex-shrink: 0;
}

.command-input {
  flex: 1;
  background: none;
  border: none;
  outline: none;
  color: #c7cdd8;
  font-size: 13px;
  font-family: 'Fira Code', monospace;
}

.command-input::placeholder {
  color: #484f58;
}

.shortcut-hint {
  padding: 0.25rem 0.5rem;
  background-color: #161b22;
  border: 1px solid #1c2128;
  border-radius: 3px;
  font-size: 11px;
  color: #8b949e;
  font-family: 'Fira Code', monospace;
}

.command-list {
  max-height: 400px;
  overflow-y: auto;
  padding: 0.5rem;
}

.command-item {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  padding: 10px 12px;
  border-radius: 4px;
  cursor: pointer;
  transition: all 0.15s ease;
  border: 1px solid transparent;
}

.command-item:hover {
  background-color: #161b22;
  border-color: #1c2128;
}

.command-item.selected {
  background-color: #162a21;
  border-color: #00d4aa;
  box-shadow: inset 0 0 0 1px #00d4aa30;
}

.command-icon {
  width: 28px;
  height: 28px;
  display: flex;
  align-items: center;
  justify-content: center;
  background-color: #161b22;
  border-radius: 4px;
  border: 1px solid #1c2128;
  flex-shrink: 0;
}

.command-icon .icon {
  width: 14px;
  height: 14px;
  color: #00d4aa;
}

.command-info {
  flex: 1;
  min-width: 0;
}

.command-name {
  font-size: 12px;
  font-weight: 500;
  color: #c7cdd8;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.command-description {
  font-size: 11px;
  color: #8b949e;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  margin-top: 2px;
}

.command-shortcut {
  padding: 3px 6px;
  background-color: #161b22;
  border: 1px solid #1c2128;
  border-radius: 3px;
  font-size: 10px;
  color: #8b949e;
  font-family: 'Fira Code', monospace;
}

.no-results {
  padding: 2rem;
  text-align: center;
  color: #484f58;
}

.command-palette-footer {
  padding: 10px 16px;
  border-top: 1px solid #1c2128;
  background-color: #0a0e14;
}

.footer-hint {
  font-size: 11px;
  color: #8b949e;
  display: flex;
  align-items: center;
  gap: 0.5rem;
  font-family: 'Fira Code', monospace;
}

.footer-hint kbd {
  padding: 2px 6px;
  background-color: #161b22;
  border: 1px solid #1c2128;
  border-radius: 3px;
  font-family: 'Fira Code', monospace;
  font-size: 10px;
  color: #8b949e;
}

/* Transitions */
.command-palette-enter-active,
.command-palette-leave-active {
  transition: opacity 0.2s ease;
}

.command-palette-enter-from,
.command-palette-leave-to {
  opacity: 0;
}

.command-palette-enter-active .command-palette,
.command-palette-leave-active .command-palette {
  transition: transform 0.2s ease, opacity 0.2s ease;
}

.command-palette-enter-from .command-palette,
.command-palette-leave-to .command-palette {
  transform: scale(0.95) translateY(-10px);
  opacity: 0;
}

/* Scrollbar styling */
.command-list::-webkit-scrollbar {
  width: 8px;
}

.command-list::-webkit-scrollbar-track {
  background: #0a0e14;
  border-radius: 4px;
}

.command-list::-webkit-scrollbar-thumb {
  background: #1c2128;
  border-radius: 4px;
}

.command-list::-webkit-scrollbar-thumb:hover {
  background: #30363d;
}
</style>

<template>
  <nav class="fixed left-0 top-0 h-full w-64 bg-white shadow-lg dark:bg-gray-800">
    <!-- Logo -->
    <div class="flex h-16 items-center justify-between px-6 border-b border-gray-200 dark:border-gray-700">
      <NuxtLink to="/dashboard" class="flex items-center gap-2">
        <div class="flex h-8 w-8 items-center justify-center rounded-lg bg-blue-600 text-white font-bold">
          L
        </div>
        <span class="text-xl font-bold text-gray-900 dark:text-white">
          LLMTrace
        </span>
      </NuxtLink>
    </div>

    <!-- Project Selector -->
    <div class="px-4 py-3 border-b border-gray-200 dark:border-gray-700">
      <USelect
        :model-value="currentProject?.id"
        :options="projectOptions"
        placeholder="Select project"
        size="sm"
        @update:model-value="handleProjectChange"
      />
    </div>

    <!-- Navigation -->
    <div class="space-y-1 px-3 py-4">
      <NuxtLink
        v-for="item in mainNavigation"
        :key="item.name"
        :to="item.href"
        class="flex items-center gap-3 rounded-md px-3 py-2 text-sm font-medium transition-colors"
        :class="isActive(item.href)
          ? 'bg-blue-50 text-blue-600 dark:bg-blue-900/20 dark:text-blue-400'
          : 'text-gray-700 hover:bg-gray-100 dark:text-gray-300 dark:hover:bg-gray-700'
        "
      >
        <UIcon :name="item.icon" class="h-5 w-5" />
        {{ item.name }}
      </NuxtLink>

      <div class="my-3 border-t border-gray-200 dark:border-gray-700" />

      <p class="px-3 text-xs font-semibold uppercase text-gray-400">
        Admin
      </p>

      <NuxtLink
        v-for="item in adminNavigation"
        :key="item.name"
        :to="item.href"
        class="flex items-center gap-3 rounded-md px-3 py-2 text-sm font-medium transition-colors"
        :class="isActive(item.href)
          ? 'bg-blue-50 text-blue-600 dark:bg-blue-900/20 dark:text-blue-400'
          : 'text-gray-700 hover:bg-gray-100 dark:text-gray-300 dark:hover:bg-gray-700'
        "
      >
        <UIcon :name="item.icon" class="h-5 w-5" />
        {{ item.name }}
      </NuxtLink>
    </div>

    <!-- User Menu -->
    <div class="absolute bottom-0 w-full border-t border-gray-200 p-4 dark:border-gray-700">
      <UDropdown :items="userMenuItems" :popper="{ placement: 'top-start' }">
        <button class="flex w-full items-center gap-3 rounded-md px-3 py-2 text-sm hover:bg-gray-100 dark:hover:bg-gray-700">
          <UAvatar size="sm" :alt="userName" />
          <div class="flex-1 text-left">
            <p class="font-medium text-gray-900 dark:text-white truncate">
              {{ userName }}
            </p>
            <p class="text-xs text-gray-500 truncate">
              {{ userEmail }}
            </p>
          </div>
          <UIcon name="i-heroicons-chevron-up-down" class="h-4 w-4 text-gray-400" />
        </button>
      </UDropdown>
    </div>
  </nav>
</template>

<script setup lang="ts">
const route = useRoute()
const { projects, currentProject, fetchProjects, selectProject, loadSavedProject } = useProjects()

// User info (would come from auth in production)
const userName = ref('User')
const userEmail = ref('user@example.com')

const mainNavigation = [
  { name: 'Dashboard', href: '/dashboard', icon: 'i-heroicons-home' },
  { name: 'Traces', href: '/traces', icon: 'i-heroicons-queue-list' },
  { name: 'Projects', href: '/projects', icon: 'i-heroicons-folder' },
  { name: 'Live Tail', href: '/live', icon: 'i-heroicons-signal' },
]

const adminNavigation = [
  { name: 'Analytics', href: '/analytics', icon: 'i-heroicons-chart-bar' },
  { name: 'Settings', href: '/settings', icon: 'i-heroicons-cog-6-tooth' },
]

const projectOptions = computed(() => {
  return projects.value.map((p) => ({
    label: p.name,
    value: p.id,
  }))
})

const userMenuItems = [
  [
    {
      label: 'Profile',
      icon: 'i-heroicons-user',
      to: '/settings?tab=profile',
    },
    {
      label: 'API Keys',
      icon: 'i-heroicons-key',
      to: '/settings?tab=api-keys',
    },
  ],
  [
    {
      label: 'Documentation',
      icon: 'i-heroicons-book-open',
      click: () => window.open('https://docs.llmtrace.io', '_blank'),
    },
  ],
  [
    {
      label: 'Sign out',
      icon: 'i-heroicons-arrow-right-on-rectangle',
      click: () => handleSignOut(),
    },
  ],
]

function isActive(href: string) {
  if (href === '/dashboard') {
    return route.path === '/dashboard'
  }
  return route.path.startsWith(href)
}

function handleProjectChange(projectId: string) {
  selectProject(projectId)
}

function handleSignOut() {
  // TODO: Implement sign out with auth
  navigateTo('/auth/login')
}

// Load projects on mount
onMounted(async () => {
  await fetchProjects()
  loadSavedProject()
})
</script>

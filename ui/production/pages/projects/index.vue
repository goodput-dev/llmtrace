<template>
  <div class="min-h-screen bg-gray-50 dark:bg-gray-900">
    <DashboardNav />

    <main class="ml-64 p-8">
      <div class="mb-8 flex items-center justify-between">
        <div>
          <h1 class="text-3xl font-bold text-gray-900 dark:text-white">
            Projects
          </h1>
          <p class="mt-2 text-gray-600 dark:text-gray-400">
            Organize your traces by project
          </p>
        </div>
        <UButton icon="i-heroicons-plus" @click="showCreateModal = true">
          Create Project
        </UButton>
      </div>

      <div v-if="loading" class="flex justify-center py-12">
        <UIcon name="i-heroicons-arrow-path" class="h-8 w-8 animate-spin text-gray-400" />
      </div>

      <div v-else-if="projects.length === 0" class="py-12 text-center">
        <UIcon name="i-heroicons-folder-plus" class="mx-auto h-16 w-16 text-gray-400" />
        <h3 class="mt-4 text-lg font-medium text-gray-900 dark:text-white">
          No projects yet
        </h3>
        <p class="mt-2 text-gray-500">
          Create a project to organize your traces
        </p>
        <UButton class="mt-4" @click="showCreateModal = true">
          Create your first project
        </UButton>
      </div>

      <div v-else class="grid gap-6 md:grid-cols-2 lg:grid-cols-3">
        <UCard
          v-for="project in projects"
          :key="project.id"
          :class="[
            'cursor-pointer transition-shadow hover:shadow-lg',
            currentProject?.id === project.id && 'ring-2 ring-blue-500',
          ]"
          @click="selectProject(project.id)"
        >
          <div class="flex items-start justify-between">
            <div>
              <h3 class="text-lg font-semibold text-gray-900 dark:text-white">
                {{ project.name }}
              </h3>
              <p v-if="project.description" class="mt-1 text-sm text-gray-500">
                {{ project.description }}
              </p>
              <p class="mt-2 text-xs text-gray-400">
                Created {{ formatDate(project.created_at) }}
              </p>
            </div>
            <UBadge v-if="currentProject?.id === project.id" color="blue">
              Active
            </UBadge>
          </div>

          <div class="mt-4 flex items-center gap-4 border-t border-gray-100 pt-4 dark:border-gray-700">
            <NuxtLink :to="`/traces?project=${project.id}`" class="text-sm text-blue-600 hover:underline">
              View traces
            </NuxtLink>
            <button class="text-sm text-gray-500 hover:text-gray-700" @click.stop="openSettings(project)">
              Settings
            </button>
          </div>
        </UCard>
      </div>
    </main>

    <!-- Create Project Modal -->
    <UModal v-model="showCreateModal">
      <UCard>
        <template #header>
          <h3 class="text-lg font-semibold">Create Project</h3>
        </template>

        <UForm :state="newProjectForm" class="space-y-4" @submit="handleCreateProject">
          <UFormGroup label="Project Name" name="name" required>
            <UInput
              v-model="newProjectForm.name"
              placeholder="e.g., My AI Assistant"
            />
          </UFormGroup>

          <UFormGroup label="Description" name="description">
            <UTextarea
              v-model="newProjectForm.description"
              placeholder="Optional description..."
              :rows="3"
            />
          </UFormGroup>
        </UForm>

        <template #footer>
          <div class="flex justify-end gap-2">
            <UButton variant="outline" @click="showCreateModal = false">
              Cancel
            </UButton>
            <UButton :loading="creating" @click="handleCreateProject">
              Create Project
            </UButton>
          </div>
        </template>
      </UCard>
    </UModal>
  </div>
</template>

<script setup lang="ts">
import type { Project } from '~/types'

const { projects, currentProject, loading, fetchProjects, createProject, selectProject } = useProjects()

const showCreateModal = ref(false)
const creating = ref(false)

const newProjectForm = reactive({
  name: '',
  description: '',
})

async function handleCreateProject() {
  if (!newProjectForm.name) return

  creating.value = true
  const project = await createProject({
    name: newProjectForm.name,
    description: newProjectForm.description || undefined,
  })

  if (project) {
    showCreateModal.value = false
    newProjectForm.name = ''
    newProjectForm.description = ''
    selectProject(project.id)
  }
  creating.value = false
}

function openSettings(project: Project) {
  // TODO: Open project settings modal
  console.log('Open settings for:', project.id)
}

function formatDate(date: string): string {
  return new Date(date).toLocaleDateString()
}

// Fetch on mount
onMounted(() => {
  fetchProjects()
})
</script>

// Projects composable for LLMTrace Production UI

import type { Project, ApiKey } from '~/types'

export function useProjects() {
  const api = useApi()

  const projects = ref<Project[]>([])
  const currentProject = ref<Project | null>(null)
  const loading = ref(false)
  const error = ref<string | null>(null)

  async function fetchProjects(): Promise<Project[]> {
    loading.value = true
    error.value = null
    try {
      const result = await api.get<Project[]>('/api/projects')
      projects.value = result
      return result
    } catch (e: any) {
      error.value = e.message
      // Return mock data for local development
      projects.value = [
        {
          id: 'default',
          name: 'Default Project',
          description: 'Default project for local development',
          created_at: new Date().toISOString(),
          updated_at: new Date().toISOString(),
          tenant_id: 'local',
        },
      ]
      return projects.value
    } finally {
      loading.value = false
    }
  }

  async function createProject(data: { name: string; description?: string }): Promise<Project | null> {
    loading.value = true
    error.value = null
    try {
      const result = await api.post<Project>('/api/projects', data)
      projects.value.push(result)
      return result
    } catch (e: any) {
      error.value = e.message
      return null
    } finally {
      loading.value = false
    }
  }

  async function selectProject(projectId: string): Promise<void> {
    const project = projects.value.find((p) => p.id === projectId)
    if (project) {
      currentProject.value = project
      // Store in localStorage for persistence
      if (process.client) {
        localStorage.setItem('llmtrace_current_project', projectId)
      }
    }
  }

  function loadSavedProject(): void {
    if (process.client) {
      const savedId = localStorage.getItem('llmtrace_current_project')
      if (savedId && projects.value.length > 0) {
        const project = projects.value.find((p) => p.id === savedId)
        if (project) {
          currentProject.value = project
        } else {
          currentProject.value = projects.value[0]
        }
      } else if (projects.value.length > 0) {
        currentProject.value = projects.value[0]
      }
    }
  }

  return {
    projects,
    currentProject,
    loading,
    error,
    fetchProjects,
    createProject,
    selectProject,
    loadSavedProject,
  }
}

export function useApiKeys() {
  const api = useApi()

  const apiKeys = ref<ApiKey[]>([])
  const loading = ref(false)
  const error = ref<string | null>(null)

  async function fetchApiKeys(): Promise<ApiKey[]> {
    loading.value = true
    error.value = null
    try {
      const result = await api.get<ApiKey[]>('/api/api-keys')
      apiKeys.value = result
      return result
    } catch (e: any) {
      error.value = e.message
      return []
    } finally {
      loading.value = false
    }
  }

  async function createApiKey(data: {
    name: string
    scopes?: string[]
    expires_in_days?: number
    project_id?: string
  }): Promise<{ api_key: ApiKey; secret: string } | null> {
    loading.value = true
    error.value = null
    try {
      const result = await api.post<{ api_key: ApiKey; secret: string }>('/api/api-keys', data)
      apiKeys.value.push(result.api_key)
      return result
    } catch (e: any) {
      error.value = e.message
      return null
    } finally {
      loading.value = false
    }
  }

  async function deleteApiKey(keyId: string): Promise<boolean> {
    loading.value = true
    error.value = null
    try {
      await api.del(`/api/api-keys/${keyId}`)
      apiKeys.value = apiKeys.value.filter((k) => k.id !== keyId)
      return true
    } catch (e: any) {
      error.value = e.message
      return false
    } finally {
      loading.value = false
    }
  }

  return {
    apiKeys,
    loading,
    error,
    fetchApiKeys,
    createApiKey,
    deleteApiKey,
  }
}

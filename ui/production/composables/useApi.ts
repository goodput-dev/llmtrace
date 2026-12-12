// Base API composable for LLMTrace Production UI

export interface ApiError {
  message: string
  status?: number
  code?: string
}

export function useApi() {
  const config = useRuntimeConfig()
  const baseUrl = config.public.apiBase as string

  async function request<T>(
    endpoint: string,
    options: RequestInit = {}
  ): Promise<T> {
    const url = `${baseUrl}${endpoint}`

    const headers: Record<string, string> = {
      'Content-Type': 'application/json',
      ...((options.headers as Record<string, string>) || {}),
    }

    // Add auth token if available (from localStorage in this simplified version)
    if (process.client) {
      const token = localStorage.getItem('llmtrace_api_token')
      if (token) {
        headers['Authorization'] = `Bearer ${token}`
      }
    }

    try {
      const response = await $fetch<T>(url, {
        method: options.method as 'GET' | 'POST' | 'PUT' | 'DELETE' | 'PATCH',
        body: options.body,
        headers,
      })
      return response
    } catch (error: any) {
      const apiError: ApiError = {
        message: error.data?.message || error.message || 'Unknown error',
        status: error.status,
        code: error.data?.code,
      }
      throw apiError
    }
  }

  function get<T>(endpoint: string, params?: Record<string, any>): Promise<T> {
    const searchParams = new URLSearchParams()
    if (params) {
      Object.entries(params).forEach(([key, value]) => {
        if (value !== undefined && value !== null) {
          if (Array.isArray(value)) {
            value.forEach((v) => searchParams.append(key, String(v)))
          } else {
            searchParams.append(key, String(value))
          }
        }
      })
    }
    const query = searchParams.toString()
    return request<T>(`${endpoint}${query ? `?${query}` : ''}`)
  }

  function post<T>(endpoint: string, body?: any): Promise<T> {
    return request<T>(endpoint, {
      method: 'POST',
      body: body ? JSON.stringify(body) : undefined,
    })
  }

  function put<T>(endpoint: string, body?: any): Promise<T> {
    return request<T>(endpoint, {
      method: 'PUT',
      body: body ? JSON.stringify(body) : undefined,
    })
  }

  function del<T>(endpoint: string): Promise<T> {
    return request<T>(endpoint, { method: 'DELETE' })
  }

  return {
    request,
    get,
    post,
    put,
    del,
  }
}

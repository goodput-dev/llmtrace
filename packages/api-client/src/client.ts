import type {
  Trace,
  Observation,
  TraceFilters,
  TraceComparison,
  ClientConfig,
  BroadcastMessage,
} from './types.js';
import { APIError } from './types.js';

/**
 * LLMTrace API Client
 *
 * Shared HTTP client for interacting with the LLMTrace backend API.
 * Works with both local and cloud modes.
 *
 * ## Local Mode (Debug UI)
 * - No authentication required
 * - Direct trace access without project scoping
 * - Optimized for developer speed
 *
 * ## Cloud Mode (Production UI)
 * - Authentication required (API key or JWT token)
 * - All operations scoped to projects
 * - Multi-tenant with RBAC
 *
 * @example
 * ```typescript
 * // Local mode
 * const client = new LLMTraceClient({ baseUrl: 'http://localhost:8080' });
 * const traces = await client.getTraces();
 *
 * // Cloud mode
 * const client = new LLMTraceClient({
 *   baseUrl: 'http://localhost:8080',
 *   apiKey: 'your-api-key'
 * });
 * const projects = await client.getProjects();
 * ```
 */
export class LLMTraceClient {
  private baseUrl: string;
  private apiKey?: string;
  private timeout: number;

  constructor(config: ClientConfig) {
    this.baseUrl = config.baseUrl.replace(/\/$/, ''); // Remove trailing slash
    this.apiKey = config.apiKey;
    this.timeout = config.timeout || 30000;
  }

  /**
   * Make an HTTP request to the API
   */
  private async request<T>(
    endpoint: string,
    options: RequestInit = {}
  ): Promise<T> {
    const url = `${this.baseUrl}${endpoint}`;
    const headers: Record<string, string> = {
      'Content-Type': 'application/json',
      ...((options.headers as Record<string, string>) || {}),
    };

    // Add API key if provided (for cloud mode)
    if (this.apiKey) {
      headers['Authorization'] = `Bearer ${this.apiKey}`;
    }

    const controller = new AbortController();
    const timeoutId = setTimeout(() => controller.abort(), this.timeout);

    try {
      const response = await fetch(url, {
        ...options,
        headers,
        signal: controller.signal,
      });

      clearTimeout(timeoutId);

      if (!response.ok) {
        const error = await response.text().catch(() => 'Unknown error');
        throw new APIError(
          `HTTP ${response.status}: ${error}`,
          response.status,
          error
        );
      }

      // Handle empty responses
      if (response.status === 204) {
        return undefined as T;
      }

      return await response.json();
    } catch (error) {
      clearTimeout(timeoutId);

      if (error instanceof APIError) {
        throw error;
      }

      if (error instanceof Error) {
        if (error.name === 'AbortError') {
          throw new APIError('Request timeout');
        }
        throw new APIError(error.message);
      }

      throw new APIError('Unknown error occurred');
    }
  }

  // ===== TRACE METHODS (LOCAL MODE) =====

  /**
   * Get all traces with optional filters
   *
   * **Local Mode Only** - Direct access without project scoping
   */
  async getTraces(filters?: TraceFilters): Promise<Trace[]> {
    const params = new URLSearchParams();

    if (filters) {
      if (filters.environment) params.append('environment', filters.environment);
      if (filters.user_id) params.append('user_id', filters.user_id);
      if (filters.tags) filters.tags.forEach(tag => params.append('tag', tag));
      if (filters.limit) params.append('limit', filters.limit.toString());
      if (filters.offset) params.append('offset', filters.offset.toString());
    }

    const query = params.toString();
    const endpoint = `/api/traces${query ? `?${query}` : ''}`;

    return this.request<Trace[]>(endpoint);
  }

  /**
   * Get a single trace by ID
   */
  async getTrace(id: string): Promise<Trace> {
    return this.request<Trace>(`/api/traces/${id}`);
  }

  /**
   * Compare multiple traces
   */
  async compareTraces(ids: string[]): Promise<TraceComparison> {
    const query = ids.map(id => `ids=${id}`).join('&');
    return this.request<TraceComparison>(`/api/traces/compare?${query}`);
  }

  // ===== OBSERVATION METHODS =====

  /**
   * Get all observations for a trace
   */
  async getObservations(traceId: string): Promise<Observation[]> {
    return this.request<Observation[]>(`/api/traces/${traceId}/observations`);
  }

  /**
   * Replay an observation with new input
   */
  async replayObservation(
    observationId: string,
    input: any
  ): Promise<Observation> {
    return this.request<Observation>(
      `/api/observations/${observationId}/replay`,
      {
        method: 'POST',
        body: JSON.stringify({ input }),
      }
    );
  }

  // ===== WEBSOCKET STREAMING =====

  /**
   * Connect to WebSocket for real-time trace updates
   *
   * @param onMessage - Callback for handling broadcast messages
   * @param onError - Optional error handler
   * @param onClose - Optional close handler
   * @returns WebSocket instance
   */
  connectWebSocket(
    onMessage: (message: BroadcastMessage) => void,
    onError?: (event: Event) => void,
    onClose?: (event: CloseEvent) => void
  ): WebSocket {
    // Determine WebSocket protocol based on base URL
    const wsProtocol = this.baseUrl.startsWith('https') ? 'wss:' : 'ws:';
    const wsUrl = this.baseUrl.replace(/^https?:/, wsProtocol) + '/ws';

    const ws = new WebSocket(wsUrl);

    ws.onmessage = (event) => {
      try {
        const message: BroadcastMessage = JSON.parse(event.data);
        onMessage(message);
      } catch (error) {
        console.error('Failed to parse WebSocket message:', error);
      }
    };

    ws.onerror = (event) => {
      if (onError) {
        onError(event);
      } else {
        console.error('WebSocket error:', event);
      }
    };

    ws.onclose = (event) => {
      if (onClose) {
        onClose(event);
      }
    };

    return ws;
  }

  // ===== AUTHENTICATION (Cloud mode only) =====

  /**
   * Login with email and password (cloud mode only)
   */
  async login(email: string, password: string): Promise<{ token: string }> {
    return this.request<{ token: string }>('/api/auth/login', {
      method: 'POST',
      body: JSON.stringify({ email, password }),
    });
  }

  /**
   * Refresh authentication token (cloud mode only)
   */
  async refreshToken(refreshToken: string): Promise<{ token: string }> {
    return this.request<{ token: string }>('/api/auth/refresh', {
      method: 'POST',
      body: JSON.stringify({ refresh_token: refreshToken }),
    });
  }

  /**
   * Update API key for subsequent requests
   */
  setApiKey(apiKey: string): void {
    this.apiKey = apiKey;
  }

  // ===== PROJECT MANAGEMENT (Cloud mode only) =====

  /**
   * Get all projects for the current user (cloud mode only)
   */
  async getProjects(): Promise<any[]> {
    return this.request<any[]>('/api/projects');
  }

  /**
   * Get a specific project by ID (cloud mode only)
   */
  async getProject(projectId: string): Promise<any> {
    return this.request<any>(`/api/projects/${projectId}`);
  }

  /**
   * Create a new project (cloud mode only)
   */
  async createProject(data: { name: string; description?: string }): Promise<any> {
    return this.request<any>('/api/projects', {
      method: 'POST',
      body: JSON.stringify(data),
    });
  }

  // ===== PROJECT-SCOPED TRACES (Cloud mode only) =====

  /**
   * Get traces for a specific project (cloud mode only)
   */
  async getProjectTraces(projectId: string, filters?: TraceFilters): Promise<Trace[]> {
    const params = new URLSearchParams();

    if (filters) {
      if (filters.environment) params.append('environment', filters.environment);
      if (filters.user_id) params.append('user_id', filters.user_id);
      if (filters.tags) filters.tags.forEach(tag => params.append('tag', tag));
      if (filters.limit) params.append('limit', filters.limit.toString());
      if (filters.offset) params.append('offset', filters.offset.toString());
    }

    const query = params.toString();
    const endpoint = `/api/projects/${projectId}/traces${query ? `?${query}` : ''}`;

    return this.request<Trace[]>(endpoint);
  }

  /**
   * Get a specific trace for a project (cloud mode only)
   */
  async getProjectTrace(projectId: string, traceId: string): Promise<Trace> {
    return this.request<Trace>(`/api/projects/${projectId}/traces/${traceId}`);
  }

  // ===== ANALYTICS (Cloud mode only) =====

  /**
   * Get analytics for a project (cloud mode only)
   */
  async getProjectAnalytics(projectId: string): Promise<any> {
    return this.request<any>(`/api/projects/${projectId}/analytics`);
  }

  /**
   * Get cost breakdown for a project (cloud mode only)
   */
  async getProjectCosts(projectId: string, params?: {
    startDate?: string;
    endDate?: string;
  }): Promise<any> {
    const searchParams = new URLSearchParams();
    if (params?.startDate) searchParams.append('start_date', params.startDate);
    if (params?.endDate) searchParams.append('end_date', params.endDate);

    const query = searchParams.toString();
    return this.request<any>(
      `/api/projects/${projectId}/analytics/costs${query ? `?${query}` : ''}`
    );
  }

  // ===== TEAM MANAGEMENT (Cloud mode only) =====

  /**
   * Get team members for a project (cloud mode only)
   */
  async getProjectTeam(projectId: string): Promise<any[]> {
    return this.request<any[]>(`/api/projects/${projectId}/team`);
  }

  /**
   * Invite a member to a project (cloud mode only)
   */
  async inviteTeamMember(projectId: string, email: string, role: string): Promise<any> {
    return this.request<any>(`/api/projects/${projectId}/team/invite`, {
      method: 'POST',
      body: JSON.stringify({ email, role }),
    });
  }

  // ===== ALERTS (Cloud mode only) =====

  /**
   * Get alerts for a project (cloud mode only)
   */
  async getProjectAlerts(projectId: string): Promise<any[]> {
    return this.request<any[]>(`/api/projects/${projectId}/alerts`);
  }

  /**
   * Create an alert for a project (cloud mode only)
   */
  async createProjectAlert(projectId: string, alert: any): Promise<any> {
    return this.request<any>(`/api/projects/${projectId}/alerts`, {
      method: 'POST',
      body: JSON.stringify(alert),
    });
  }
}

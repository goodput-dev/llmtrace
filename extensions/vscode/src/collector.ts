import * as vscode from 'vscode';
import WebSocket from 'ws';
import { Trace, Observation, LiveTailMessage, DebugCommand, DebugEvent, FunctionMetrics } from './types';

export class CollectorClient {
  private httpUrl: string;
  private wsUrl: string;
  private liveTailWs: WebSocket | null = null;
  private debugWs: WebSocket | null = null;
  private connected: boolean = false;

  private _onTrace = new vscode.EventEmitter<{ event: string; trace: Trace }>();
  private _onObservation = new vscode.EventEmitter<{ event: string; observation: Observation }>();
  private _onDebugEvent = new vscode.EventEmitter<DebugEvent>();
  private _onConnectionChange = new vscode.EventEmitter<boolean>();

  readonly onTrace = this._onTrace.event;
  readonly onObservation = this._onObservation.event;
  readonly onDebugEvent = this._onDebugEvent.event;
  readonly onConnectionChange = this._onConnectionChange.event;

  constructor(collectorUrl: string) {
    this.httpUrl = collectorUrl;
    this.wsUrl = collectorUrl.replace('http', 'ws');
  }

  async connect(): Promise<void> {
    try {
      // Test HTTP connection first
      const response = await fetch(`${this.httpUrl}/api/traces?limit=1`);
      if (!response.ok) {
        throw new Error(`HTTP ${response.status}: ${response.statusText}`);
      }

      // Connect to live tail WebSocket
      await this.connectLiveTail();

      this.connected = true;
      this._onConnectionChange.fire(true);
    } catch (error) {
      this.connected = false;
      this._onConnectionChange.fire(false);
      throw error;
    }
  }

  private async connectLiveTail(): Promise<void> {
    return new Promise((resolve, reject) => {
      this.liveTailWs = new WebSocket(`${this.wsUrl}/api/live/tail`);

      this.liveTailWs.on('open', () => {
        resolve();
      });

      this.liveTailWs.on('message', (data) => {
        try {
          const msg: LiveTailMessage = JSON.parse(data.toString());
          if (msg.type === 'trace') {
            this._onTrace.fire({ event: msg.event, trace: msg.data as Trace });
          } else if (msg.type === 'observation') {
            this._onObservation.fire({ event: msg.event, observation: msg.data as Observation });
          }
        } catch (err) {
          console.error('Failed to parse live tail message:', err);
        }
      });

      this.liveTailWs.on('error', (err) => {
        reject(err);
      });

      this.liveTailWs.on('close', () => {
        this.connected = false;
        this._onConnectionChange.fire(false);
      });
    });
  }

  async connectDebug(): Promise<void> {
    return new Promise((resolve, reject) => {
      this.debugWs = new WebSocket(`${this.wsUrl}/api/debug/control`);

      this.debugWs.on('open', () => {
        resolve();
      });

      this.debugWs.on('message', (data) => {
        try {
          const event: DebugEvent = JSON.parse(data.toString());
          this._onDebugEvent.fire(event);
        } catch (err) {
          console.error('Failed to parse debug event:', err);
        }
      });

      this.debugWs.on('error', (err) => {
        reject(err);
      });
    });
  }

  sendDebugCommand(command: DebugCommand): void {
    if (this.debugWs && this.debugWs.readyState === WebSocket.OPEN) {
      this.debugWs.send(JSON.stringify(command));
    }
  }

  disconnect(): void {
    if (this.liveTailWs) {
      this.liveTailWs.close();
      this.liveTailWs = null;
    }
    if (this.debugWs) {
      this.debugWs.close();
      this.debugWs = null;
    }
    this.connected = false;
    this._onConnectionChange.fire(false);
  }

  isConnected(): boolean {
    return this.connected;
  }

  // HTTP API methods

  async getTraces(options: { limit?: number; offset?: number; search?: string } = {}): Promise<Trace[]> {
    const params = new URLSearchParams();
    if (options.limit) params.append('limit', options.limit.toString());
    if (options.offset) params.append('offset', options.offset.toString());
    if (options.search) params.append('search', options.search);

    const response = await fetch(`${this.httpUrl}/api/traces?${params}`);
    if (!response.ok) {
      throw new Error(`Failed to fetch traces: ${response.statusText}`);
    }
    return response.json() as Promise<Trace[]>;
  }

  async getTrace(id: string): Promise<Trace> {
    const response = await fetch(`${this.httpUrl}/api/traces/${id}`);
    if (!response.ok) {
      throw new Error(`Failed to fetch trace: ${response.statusText}`);
    }
    return response.json() as Promise<Trace>;
  }

  async getObservations(traceId: string): Promise<Observation[]> {
    const response = await fetch(`${this.httpUrl}/api/traces/${traceId}/observations`);
    if (!response.ok) {
      throw new Error(`Failed to fetch observations: ${response.statusText}`);
    }
    return response.json() as Promise<Observation[]>;
  }

  async getObservation(id: string): Promise<Observation> {
    const response = await fetch(`${this.httpUrl}/api/observations/${id}`);
    if (!response.ok) {
      throw new Error(`Failed to fetch observation: ${response.statusText}`);
    }
    return response.json() as Promise<Observation>;
  }

  /**
   * Search traces with filters
   */
  async searchTraces(options: {
    name?: string;
    environment?: string;
    userId?: string;
    error?: boolean;
    minCost?: number;
    maxCost?: number;
    limit?: number;
  } = {}): Promise<Trace[]> {
    const params = new URLSearchParams();
    if (options.name) params.append('name', options.name);
    if (options.environment) params.append('environment', options.environment);
    if (options.userId) params.append('user_id', options.userId);
    if (options.error !== undefined) params.append('error', options.error.toString());
    if (options.minCost !== undefined) params.append('min_cost', options.minCost.toString());
    if (options.maxCost !== undefined) params.append('max_cost', options.maxCost.toString());
    if (options.limit) params.append('limit', options.limit.toString());

    const response = await fetch(`${this.httpUrl}/api/traces/search?${params}`);
    if (!response.ok) {
      throw new Error(`Failed to search traces: ${response.statusText}`);
    }
    return response.json() as Promise<Trace[]>;
  }

  /**
   * Get aggregated metrics for functions
   */
  async getFunctionMetrics(): Promise<FunctionMetrics[]> {
    try {
      // Query for function-level aggregated metrics
      const response = await fetch(`${this.httpUrl}/api/metrics/functions`);
      if (!response.ok) {
        // If endpoint doesn't exist, calculate from traces
        return this.calculateFunctionMetrics();
      }
      return response.json() as Promise<FunctionMetrics[]>;
    } catch {
      // Fallback to calculating from traces
      return this.calculateFunctionMetrics();
    }
  }

  /**
   * Create a share link for a trace
   */
  async createShareLink(traceId: string, options: {
    title?: string;
    highlightSpanId?: string;
    expiresInHours?: number;
  } = {}): Promise<{ id: string; url: string }> {
    const response = await fetch(`${this.httpUrl}/api/traces/${traceId}/share`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        title: options.title,
        highlight_span_id: options.highlightSpanId,
        expires_in_hours: options.expiresInHours
      })
    });

    if (!response.ok) {
      throw new Error(`Failed to create share link: ${response.statusText}`);
    }

    const result = await response.json() as { id: string; url: string };
    return result;
  }

  /**
   * Get share links for a trace
   */
  async getShareLinks(traceId: string): Promise<Array<{
    id: string;
    title?: string;
    expires_at?: string;
    access_count: number;
    created_at: string;
  }>> {
    const response = await fetch(`${this.httpUrl}/api/traces/${traceId}/shares`);
    if (!response.ok) {
      throw new Error(`Failed to get share links: ${response.statusText}`);
    }
    return response.json() as Promise<Array<{
      id: string;
      title?: string;
      expires_at?: string;
      access_count: number;
      created_at: string;
    }>>;
  }

  /**
   * Revoke a share link
   */
  async revokeShareLink(traceId: string, linkId: string): Promise<void> {
    const response = await fetch(`${this.httpUrl}/api/traces/${traceId}/share/${linkId}`, {
      method: 'DELETE'
    });
    if (!response.ok) {
      throw new Error(`Failed to revoke share link: ${response.statusText}`);
    }
  }

  /**
   * Get the base URL for the collector
   */
  getBaseUrl(): string {
    return this.httpUrl;
  }

  /**
   * Calculate function metrics from recent traces
   */
  private async calculateFunctionMetrics(): Promise<FunctionMetrics[]> {
    try {
      const traces = await this.getTraces({ limit: 100 });
      const metricsMap = new Map<string, {
        callCount: number;
        totalLatency: number;
        totalCost: number;
        errorCount: number;
      }>();

      for (const trace of traces) {
        const name = trace.name || 'unknown';
        const existing = metricsMap.get(name) || {
          callCount: 0,
          totalLatency: 0,
          totalCost: 0,
          errorCount: 0
        };

        existing.callCount++;
        if (trace.duration) existing.totalLatency += trace.duration;
        if (trace.total_cost) existing.totalCost += trace.total_cost;
        if (trace.has_error) existing.errorCount++;

        metricsMap.set(name, existing);
      }

      const results: FunctionMetrics[] = [];
      for (const [name, data] of metricsMap.entries()) {
        results.push({
          functionName: name,
          callCount: data.callCount,
          avgLatency: data.callCount > 0 ? data.totalLatency / data.callCount : 0,
          totalCost: data.totalCost,
          errorRate: data.callCount > 0 ? data.errorCount / data.callCount : 0
        });
      }

      return results;
    } catch {
      return [];
    }
  }

  dispose(): void {
    this.disconnect();
    this._onTrace.dispose();
    this._onObservation.dispose();
    this._onDebugEvent.dispose();
    this._onConnectionChange.dispose();
  }
}

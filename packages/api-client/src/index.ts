/**
 * @llmtrace/api-client
 *
 * Shared API client for LLMTrace UIs
 *
 * Usage:
 *
 * ```typescript
 * import { LLMTraceClient } from '@llmtrace/api-client';
 *
 * // Local mode (no auth)
 * const client = new LLMTraceClient({
 *   baseUrl: 'http://localhost:8080'
 * });
 *
 * // Cloud mode (with auth)
 * const client = new LLMTraceClient({
 *   baseUrl: 'http://localhost:8080',
 *   apiKey: 'your-api-key'
 * });
 *
 * // Fetch traces
 * const traces = await client.getTraces();
 *
 * // WebSocket streaming
 * const ws = client.connectWebSocket((message) => {
 *   console.log('Received:', message);
 * });
 * ```
 */

export { LLMTraceClient } from './client.js';
export type {
  Trace,
  Observation,
  ObservationTreeNode,
  TraceFilters,
  BroadcastMessage,
  TraceComparison,
  ClientConfig,
} from './types.js';
export { APIError } from './types.js';

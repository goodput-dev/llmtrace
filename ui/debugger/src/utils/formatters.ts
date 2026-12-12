/**
 * Formatting utilities for the Debug UI
 */

/**
 * Format a timestamp to a human-readable format
 */
export function formatTimestamp(dateString?: string): string {
  if (!dateString) return 'N/A'
  const date = new Date(dateString)
  return date.toLocaleString('en-US', {
    month: 'short',
    day: 'numeric',
    year: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit'
  })
}

/**
 * Format a timestamp to relative time (e.g., "2m ago", "3h ago")
 */
export function formatRelativeTime(dateString?: string): string {
  if (!dateString) return ''
  const date = new Date(dateString)
  const now = new Date()
  const diffMs = now.getTime() - date.getTime()
  const diffSec = Math.floor(diffMs / 1000)
  const diffMin = Math.floor(diffSec / 60)
  const diffHour = Math.floor(diffMin / 60)
  const diffDay = Math.floor(diffHour / 24)

  if (diffSec < 10) return 'just now'
  if (diffSec < 60) return `${diffSec}s ago`
  if (diffMin < 60) return `${diffMin}m ago`
  if (diffHour < 24) return `${diffHour}h ago`
  if (diffDay < 7) return `${diffDay}d ago`
  if (diffDay < 30) return `${Math.floor(diffDay / 7)}w ago`
  if (diffDay < 365) return `${Math.floor(diffDay / 30)}mo ago`
  return `${Math.floor(diffDay / 365)}y ago`
}

/**
 * Format duration in milliseconds to human-readable format
 */
export function formatDuration(ms?: number): string {
  if (ms === undefined || ms === null) return 'N/A'
  if (ms < 1) return `${(ms * 1000).toFixed(0)}μs`
  if (ms < 1000) return `${ms.toFixed(0)}ms`
  if (ms < 60000) return `${(ms / 1000).toFixed(2)}s`
  if (ms < 3600000) return `${(ms / 60000).toFixed(1)}m`
  return `${(ms / 3600000).toFixed(1)}h`
}

/**
 * Format cost in USD
 */
export function formatCost(cost?: number): string {
  if (cost === undefined || cost === null) return 'N/A'
  if (cost === 0) return '$0.00'
  if (cost < 0.0001) return `$${cost.toExponential(2)}`
  if (cost < 1) return `$${cost.toFixed(4)}`
  return `$${cost.toFixed(2)}`
}

/**
 * Format token count with commas
 */
export function formatTokens(tokens?: number): string {
  if (tokens === undefined || tokens === null) return 'N/A'
  return tokens.toLocaleString()
}

/**
 * Truncate a UUID or long string
 */
export function truncateId(id: string, length: number = 8): string {
  if (!id) return 'N/A'
  if (id.length <= length) return id
  return id.substring(0, length) + '...'
}

/**
 * Format user ID (truncate if UUID, otherwise full)
 */
export function formatUserId(userId?: string): string {
  if (!userId) return 'N/A'
  // Check if it looks like a UUID
  if (userId.length > 20 && (userId.includes('-') || /^[0-9a-f]{32,}$/i.test(userId))) {
    return truncateId(userId, 8)
  }
  return userId
}

/**
 * Format bytes to human-readable size
 */
export function formatBytes(bytes?: number): string {
  if (bytes === undefined || bytes === null) return 'N/A'
  if (bytes === 0) return '0 B'
  const k = 1024
  const sizes = ['B', 'KB', 'MB', 'GB', 'TB']
  const i = Math.floor(Math.log(bytes) / Math.log(k))
  return `${(bytes / Math.pow(k, i)).toFixed(2)} ${sizes[i]}`
}

/**
 * Format percentage
 */
export function formatPercent(value: number, total: number): string {
  if (total === 0) return '0%'
  return `${((value / total) * 100).toFixed(1)}%`
}

/**
 * Truncate text with ellipsis
 */
export function truncate(text: string, maxLength: number = 100): string {
  if (!text || text.length <= maxLength) return text
  return text.substring(0, maxLength) + '...'
}

/**
 * Extract meaningful text from JSON objects
 */
export function extractTextFromJSON(data: any): string {
  if (typeof data === 'string') return data
  if (typeof data === 'object') {
    // Common field names for text content
    const textFields = ['query', 'prompt', 'response', 'text', 'message', 'content', 'body']
    for (const field of textFields) {
      if (data[field]) {
        return typeof data[field] === 'string' ? data[field] : JSON.stringify(data[field])
      }
    }
    return JSON.stringify(data)
  }
  return String(data)
}

/**
 * Format observation type to display name
 */
export function formatObservationType(type: string): string {
  const typeMap: Record<string, string> = {
    'GENERATION': 'Generation',
    'SPAN': 'Span',
    'EVENT': 'Event',
    'TOOL': 'Tool Call',
    'RETRIEVAL': 'Retrieval'
  }
  return typeMap[type] || type
}

/**
 * Get color for observation type
 */
export function getObservationTypeColor(type: string): string {
  const colorMap: Record<string, string> = {
    'GENERATION': '#10b981',  // green
    'SPAN': '#3b82f6',        // blue
    'EVENT': '#8b5cf6',       // purple
    'TOOL': '#f59e0b',        // amber
    'RETRIEVAL': '#06b6d4'    // cyan
  }
  return colorMap[type] || '#6b7280'
}

/**
 * Get color for environment
 */
export function getEnvironmentColor(env: string): string {
  const colorMap: Record<string, string> = {
    'production': '#dc2626',   // red
    'staging': '#f59e0b',      // amber
    'development': '#10b981'   // green
  }
  return colorMap[env.toLowerCase()] || '#6b7280'
}

/**
 * Calculate cost per token
 */
export function calculateCostPerToken(cost: number, tokens: number): number {
  if (tokens === 0) return 0
  return cost / tokens
}

/**
 * Estimate tokens from text (rough approximation)
 */
export function estimateTokens(text: string): number {
  // Rough estimate: ~4 characters per token
  return Math.ceil(text.length / 4)
}

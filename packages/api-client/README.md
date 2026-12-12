# @llmtrace/api-client

Shared TypeScript API client for LLMTrace UIs.

## Features

- Full TypeScript support with type definitions
- **Dual-mode support**: Local (debug) and Cloud (production)
- WebSocket support for real-time updates
- Authentication support for cloud mode
- Consistent error handling
- Request timeout handling

## Architecture

LLMTrace has **two distinct API surfaces**:

### Local Mode (Debug UI)
- ❌ No authentication
- ❌ No multi-tenancy
- ✅ Direct trace access
- ✅ Fast, optimized for developer speed
- **Use case**: Local development, debugging, rapid iteration

### Cloud Mode (Production UI)
- ✅ Authentication required (JWT/API keys)
- ✅ Multi-tenant with projects
- ✅ RBAC and team management
- ✅ Analytics, alerts, audit logs
- **Use case**: Production monitoring, team collaboration

## Installation

```bash
# From debug UI or production UI
npm install @llmtrace/api-client

# Or with pnpm (for monorepo)
pnpm add @llmtrace/api-client
```

## Usage

### Local Mode (No Authentication)

```typescript
import { LLMTraceClient } from '@llmtrace/api-client';

const client = new LLMTraceClient({
  baseUrl: 'http://localhost:8080'
});

// Fetch traces
const traces = await client.getTraces();

// Fetch specific trace
const trace = await client.getTrace('trace-id');

// Fetch observations for a trace
const observations = await client.getObservations('trace-id');
```

### Cloud Mode (With Authentication)

```typescript
import { LLMTraceClient } from '@llmtrace/api-client';

const client = new LLMTraceClient({
  baseUrl: 'http://localhost:8080',
  apiKey: 'your-api-key'
});

// Or login with credentials
const { token } = await client.login('user@example.com', 'password');
client.setApiKey(token);

// Work with projects (cloud mode only)
const projects = await client.getProjects();
const project = projects[0];

// Get project-scoped traces
const traces = await client.getProjectTraces(project.id);

// Get analytics
const analytics = await client.getProjectAnalytics(project.id);
const costs = await client.getProjectCosts(project.id, {
  startDate: '2024-01-01',
  endDate: '2024-01-31'
});

// Team management
const team = await client.getProjectTeam(project.id);
await client.inviteTeamMember(project.id, 'user@example.com', 'member');

// Alerts
const alerts = await client.getProjectAlerts(project.id);
await client.createProjectAlert(project.id, {
  name: 'High Latency',
  condition: 'latency > 5000',
  channels: ['email']
});
```

### WebSocket Streaming

```typescript
const ws = client.connectWebSocket(
  (message) => {
    switch (message.type) {
      case 'TraceCreated':
        console.log('New trace:', message.trace_id);
        break;
      case 'TraceUpdated':
        console.log('Updated trace:', message.trace_id);
        break;
    }
  },
  (error) => console.error('WebSocket error:', error),
  (event) => console.log('WebSocket closed')
);

// Close when done
ws.close();
```

### Error Handling

```typescript
import { APIError } from '@llmtrace/api-client';

try {
  const traces = await client.getTraces();
} catch (error) {
  if (error instanceof APIError) {
    console.error('API Error:', error.message, error.status);
  }
}
```

## API Reference

### `LLMTraceClient`

#### Constructor

```typescript
new LLMTraceClient(config: ClientConfig)
```

**ClientConfig:**
- `baseUrl: string` - Base URL of the LLMTrace API
- `apiKey?: string` - Optional API key for authentication
- `timeout?: number` - Request timeout in milliseconds (default: 30000)

#### Methods

**Local Mode - Traces (no project scoping):**
- `getTraces(filters?: TraceFilters): Promise<Trace[]>` - List all traces
- `getTrace(id: string): Promise<Trace>` - Get trace by ID
- `compareTraces(ids: string[]): Promise<TraceComparison>` - Compare traces

**Local Mode - Observations:**
- `getObservations(traceId: string): Promise<Observation[]>` - Get trace observations
- `replayObservation(observationId: string, input: any): Promise<Observation>` - Replay observation

**Both Modes - WebSocket:**
- `connectWebSocket(onMessage, onError?, onClose?): WebSocket` - Real-time updates

**Cloud Mode - Authentication:**
- `login(email: string, password: string): Promise<{ token: string }>` - Login
- `refreshToken(refreshToken: string): Promise<{ token: string }>` - Refresh token
- `setApiKey(apiKey: string): void` - Set API key

**Cloud Mode - Projects:**
- `getProjects(): Promise<any[]>` - List user's projects
- `getProject(projectId: string): Promise<any>` - Get project details
- `createProject(data): Promise<any>` - Create new project

**Cloud Mode - Project-scoped Traces:**
- `getProjectTraces(projectId: string, filters?): Promise<Trace[]>` - List project traces
- `getProjectTrace(projectId: string, traceId: string): Promise<Trace>` - Get project trace

**Cloud Mode - Analytics:**
- `getProjectAnalytics(projectId: string): Promise<any>` - Get project analytics
- `getProjectCosts(projectId: string, params?): Promise<any>` - Get cost breakdown

**Cloud Mode - Team Management:**
- `getProjectTeam(projectId: string): Promise<any[]>` - List team members
- `inviteTeamMember(projectId: string, email: string, role: string): Promise<any>` - Invite member

**Cloud Mode - Alerts:**
- `getProjectAlerts(projectId: string): Promise<any[]>` - List alerts
- `createProjectAlert(projectId: string, alert: any): Promise<any>` - Create alert

## Development

```bash
# Build
npm run build

# Type check
npm run type-check

# Watch mode
npm run dev
```

## License

MIT

# LLMTrace UI Architecture

> Multi-surface UI strategy for developer-focused debugging and production monitoring

## Philosophy

**Developer Experience First**: LLMTrace provides different UI surfaces optimized for different use cases and environments, all consuming the same Rust backend API.

## UI Surfaces

### 1. 🔍 Debug UI (Web) - `ui/debugger/`

**Purpose**: Fast iteration debugging during development

**Technology**: Vue 3 + Vite + TailwindCSS + Skeleton UI

**Use Cases**:
- Local development debugging
- Rapid prompt iteration
- Live tail mode for real-time feedback
- Trace replay and comparison
- Plugin development workflow

**Characteristics**:
- **No authentication** - runs locally, trusted environment
- **No multi-tenancy** - single developer, single project
- **Optimized for speed** - instant feedback, hot reload
- **Developer-centric UX** - keyboard shortcuts, command palette
- **Runs on**: `llmtrace local` mode

**Current Features**:
- ✅ Trace list view
- ✅ Trace detail panel with waterfall
- ✅ Live tail mode (SSE streaming)
- ✅ Trace comparison (diff view)
- ✅ JSON viewer
- ✅ Command palette
- ✅ Plugin metadata display

**Routes**:
```
/              - Trace list and debugger
/live          - Live tail mode
/trace/:id     - Trace detail view
/compare/:ids  - Compare multiple traces
```

---

### 2. 🌐 Production UI (Web) - `ui/production/`

**Purpose**: Operations monitoring and team collaboration

**Technology**: Nuxt 3 (Vue 3) + TailwindCSS + Nuxt UI

**Use Cases**:
- Production monitoring and alerting
- Multi-tenant trace management
- Team collaboration and sharing
- Cost tracking and budgets
- Performance regression detection
- Quality assurance dashboards

**Characteristics**:
- **Authentication required** - API keys, projects, users
- **Multi-tenant** - isolated data per project/organization
- **Enterprise features** - RBAC, audit logs, quotas
- **Operations-centric UX** - dashboards, alerts, analytics
- **Runs on**: `llmtrace cloud` mode

**Planned Features**:
- 🔲 Authentication & authorization (@sidebase/nuxt-auth)
- 🔲 Multi-tenant project management
- 🔲 Team collaboration (comments, sharing)
- 🔲 Cost tracking dashboards
- 🔲 Performance regression alerts
- 🔲 Advanced analytics and trends
- 🔲 Golden test management
- 🔲 Evaluation dashboards
- 🔲 API key management
- 🔲 Audit logs

**Routes** (planned):
```
/auth/login           - Authentication
/dashboard            - Overview dashboard
/projects/:id/traces  - Project traces
/projects/:id/tests   - Golden tests
/projects/:id/costs   - Cost tracking
/projects/:id/alerts  - Alert configuration
/team                 - Team management
/settings             - Project settings
```

---

### 3. 💻 VS Code Extension - `extensions/vscode/`

**Purpose**: In-editor debugging and testing

**Technology**: TypeScript + VS Code Extension API

**Use Cases**:
- Hover over LLM calls to see recent performance
- Right-click → "View in LLMTrace"
- Inline suggestions: "This prompt is expensive"
- Jump from trace to source code
- Run golden tests from editor
- Quick trace replay

**Characteristics**:
- **Embedded in IDE** - no context switching
- **Source-aware** - correlates traces with code
- **Quick actions** - jump to trace, replay, test
- **Integrates with debug UI** - opens localhost:port

**Planned Features** (ROADMAP Feature #10):
- 🔲 CodeLens for LLM call performance
- 🔲 Hover tooltips with trace data
- 🔲 Command palette integration
- 🔲 Test runner integration
- 🔲 Inline cost estimates
- 🔲 Quick trace replay

---

### 4. 🖥️ Desktop Application (Tauri) - `ui/desktop/`

**Purpose**: Native desktop debugging experience

**Technology**: Tauri + Vue 3 (reuse debugger UI code)

**Use Cases**:
- Developers who prefer native apps over browser
- Offline trace viewing and analysis
- System tray integration
- Native file system access
- Better performance for large datasets

**Characteristics**:
- **Native performance** - Rust + WebView
- **Offline capable** - local database access
- **System integration** - notifications, tray, shortcuts
- **Reuses debug UI** - shared Vue components
- **Cross-platform** - macOS, Windows, Linux

**Future Features**:
- 🔲 System tray icon with quick stats
- 🔲 Native notifications for trace events
- 🔲 Offline trace analysis
- 🔲 Local file export/import
- 🔲 Multiple workspace support
- 🔲 Global keyboard shortcuts

---

### 5. 📱 Mobile Companion (Future) - `ui/mobile/`

**Purpose**: On-the-go monitoring

**Technology**: React Native / Flutter (TBD)

**Use Cases**:
- View production alerts on mobile
- Quick trace inspection
- Acknowledge alerts
- View cost dashboards

**Characteristics**:
- **Read-only** - viewing and monitoring only
- **Alert-focused** - push notifications
- **Responsive** - works on tablet too

**Future Features**:
- 🔲 Push notifications for alerts
- 🔲 Trace list and detail view
- 🔲 Cost dashboard
- 🔲 Alert acknowledgment

---

## Architecture Diagram

```
┌─────────────────────────────────────────────────────────────┐
│                      LLMTrace Rust Backend                   │
│                                                              │
│  ┌──────────────────────────────────────────────────────┐  │
│  │                 Shared HTTP API                       │  │
│  │  • GET /api/traces                                    │  │
│  │  • GET /api/traces/:id                                │  │
│  │  • GET /api/observations/:trace_id                    │  │
│  │  • POST /api/observations/:id/replay                  │  │
│  │  • GET /api/traces/compare?ids=...                    │  │
│  │  • GET /api/stream/traces (SSE)                       │  │
│  │  • POST /api/auth/login (cloud mode only)            │  │
│  └──────────────────────────────────────────────────────┘  │
│                                                              │
│  ┌─────────────┐  ┌──────────────┐  ┌──────────────────┐  │
│  │ Local Mode  │  │ Agent Mode   │  │ Cloud Mode       │  │
│  │ - DuckDB    │  │ - Forward    │  │ - ClickHouse     │  │
│  │ - Debug UI  │  │ - No UI      │  │ - Production UI  │  │
│  │ - No Auth   │  │              │  │ - Multi-tenant   │  │
│  └─────────────┘  └──────────────┘  └──────────────────┘  │
└─────────────────────────────────────────────────────────────┘
                               │
                ┌──────────────┼──────────────┐
                │              │              │
        ┌───────▼──────┐ ┌────▼─────┐ ┌──────▼────────┐
        │ Debug UI     │ │Production│ │ VS Code       │
        │ (Vue.js)     │ │UI(Nuxt 3)│ │ Extension     │
        │              │ │          │ │               │
        │ Local only   │ │Cloud mode│ │ Local mode    │
        │ No auth      │ │Multi-tent│ │ No auth       │
        └──────────────┘ └──────────┘ └───────────────┘
                               │
                ┌──────────────┼──────────────┐
                │              │              │
        ┌───────▼──────┐ ┌────▼─────┐ ┌──────▼────────┐
        │ Desktop App  │ │ Mobile   │ │ IntelliJ      │
        │ (Tauri+Vue)  │ │ (Future) │ │ Plugin        │
        │              │ │          │ │ (Future)      │
        │ Local mode   │ │Cloud mode│ │ Local mode    │
        └──────────────┘ └──────────┘ └───────────────┘
```

---

## API Separation Strategy

LLMTrace uses **different API endpoints** based on the mode (local vs cloud) to optimize for different use cases:

### Local Mode APIs (Debug UI)

**Philosophy**: Simple, direct access with no authentication overhead. Optimized for developer speed and iteration.

**Base Path**: `/api/...`

**Endpoints**:
```
# Traces (no project scoping)
GET  /api/traces                    # List all traces
GET  /api/traces/:id                # Get trace detail
GET  /api/traces/compare?ids=...    # Compare multiple traces

# Observations
GET  /api/traces/:id/observations   # Get observations for trace
POST /api/observations/:id/replay   # Replay observation with new input

# Real-time Streaming
GET  /ws                            # WebSocket for live updates

# Golden Tests & Evaluations (local mode)
GET  /api/tests                     # List golden tests
POST /api/tests/:id/run             # Run test
GET  /api/evaluations               # List evaluations
```

**Characteristics**:
- ❌ No authentication required
- ❌ No multi-tenancy (project_id not required)
- ✅ Direct trace access
- ✅ Fast, no RBAC overhead
- ✅ Single developer context

---

### Cloud Mode APIs (Production UI)

**Philosophy**: Multi-tenant, secure, enterprise-ready. All operations are scoped to projects with proper authorization.

**Base Path**: `/api/...`

**Endpoints**:
```
# Authentication
POST /api/auth/login                # Email/password login
POST /api/auth/register             # User registration
POST /api/auth/refresh              # Refresh access token
POST /api/auth/logout               # Logout
GET  /api/auth/me                   # Get current user

# Projects (Multi-tenant)
GET  /api/projects                        # List user's projects
GET  /api/projects/:id                    # Get project details
POST /api/projects                        # Create project
PUT  /api/projects/:id                    # Update project
DELETE /api/projects/:id                  # Delete project

# Traces (Project-scoped)
GET  /api/projects/:id/traces             # List project traces
GET  /api/projects/:id/traces/:trace_id   # Get trace detail
GET  /api/projects/:id/traces/compare     # Compare traces

# Analytics & Metrics (Production-only)
GET  /api/projects/:id/analytics          # Cost tracking, performance metrics
GET  /api/projects/:id/analytics/costs    # Cost breakdown
GET  /api/projects/:id/analytics/latency  # Latency trends
GET  /api/projects/:id/analytics/errors   # Error rates

# Alerts (Production-only)
GET  /api/projects/:id/alerts             # List alerts
POST /api/projects/:id/alerts             # Create alert
PUT  /api/projects/:id/alerts/:alert_id   # Update alert
DELETE /api/projects/:id/alerts/:alert_id # Delete alert

# Team Management (Production-only)
GET  /api/projects/:id/team               # List team members
POST /api/projects/:id/team/invite        # Invite member
DELETE /api/projects/:id/team/:user_id    # Remove member
PUT  /api/projects/:id/team/:user_id/role # Update member role

# API Keys (Production-only)
GET  /api/keys                            # List user's API keys
POST /api/keys                            # Create API key
DELETE /api/keys/:id                      # Revoke API key

# Audit Logs (Production-only)
GET  /api/projects/:id/audit              # Project audit trail
GET  /api/audit                           # User audit trail

# Golden Tests & Evaluations (production mode)
GET  /api/projects/:id/tests              # List golden tests
POST /api/projects/:id/tests/:test_id/run # Run test
GET  /api/projects/:id/evaluations        # List evaluations
```

**Characteristics**:
- ✅ Authentication required (JWT tokens, API keys)
- ✅ Multi-tenant (all operations scoped to project_id)
- ✅ RBAC (owner, admin, member, viewer roles)
- ✅ Audit logging
- ✅ Rate limiting and quotas
- ✅ Team collaboration features

---

### API Design Principles

1. **No Shared Endpoints**: Local and cloud modes have **completely separate** API surface areas
2. **Project Scoping**: All cloud mode endpoints require `project_id` in the path
3. **Authentication**: Cloud mode requires `Authorization: Bearer <token>` header
4. **Backward Compatibility**: Debug UI never requires authentication
5. **API Client Abstraction**: Shared `@llmtrace/api-client` handles both modes transparently

---

## UI Surface Comparison

| Feature | Debug UI (Web) | Production UI (Web) | VS Code Ext | Desktop App | Mobile App |
|---------|----------------|---------------------|-------------|-------------|------------|
| **Auth** | ❌ None | ✅ Required | ❌ None | ❌ None | ✅ Required |
| **Multi-tenant** | ❌ | ✅ | ❌ | ❌ | ✅ |
| **Mode** | Local | Cloud | Local | Local | Cloud |
| **Trace List** | ✅ | ✅ | ❌ | ✅ | ✅ |
| **Trace Detail** | ✅ | ✅ | 🟡 Popup | ✅ | ✅ |
| **Live Tail** | ✅ | ✅ | ❌ | ✅ | ❌ |
| **Trace Replay** | ✅ | ✅ | ✅ | ✅ | ❌ |
| **Comparison** | ✅ | ✅ | ❌ | ✅ | ❌ |
| **Golden Tests** | ✅ | ✅ | ✅ | ✅ | ❌ |
| **Evaluations** | ✅ | ✅ | 🟡 Inline | ✅ | ❌ |
| **Cost Tracking** | 🔲 | 🔲 | 🟡 Hover | 🔲 | 🔲 |
| **Analytics** | ❌ | ✅ | ❌ | ❌ | ✅ |
| **Alerts** | ❌ | ✅ | ❌ | ❌ | ✅ |
| **Team Features** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **Offline** | ❌ | ❌ | ✅ | ✅ | 🟡 Cached |
| **Code Jump** | ❌ | ❌ | ✅ | ❌ | ❌ |
| **Notifications** | ❌ | ✅ | ✅ | ✅ | ✅ |

---

## Shared Components Strategy

### Shared API Client (`packages/api-client/`)

TypeScript/JavaScript API client shared across all UIs:

```typescript
// packages/api-client/src/index.ts
export class LLMTraceClient {
  constructor(baseUrl: string, apiKey?: string);

  // Traces
  async getTraces(filters?: TraceFilters): Promise<Trace[]>;
  async getTrace(id: string): Promise<Trace>;
  async compareTraces(ids: string[]): Promise<TraceComparison>;

  // Observations
  async getObservations(traceId: string): Promise<Observation[]>;
  async replayObservation(id: string, input: any): Promise<Observation>;

  // Live tail
  streamTraces(callback: (trace: Trace) => void): EventSource;

  // Auth (cloud mode only)
  async login(email: string, password: string): Promise<AuthToken>;
  async refreshToken(): Promise<AuthToken>;
}
```

**Used by**:
- ✅ Debug UI (Web)
- ✅ Production UI (Web)
- ✅ VS Code Extension
- ✅ Desktop App
- ✅ Mobile App (future)

### Shared UI Components (`packages/ui-components/`)

Framework-agnostic UI components (headless):

```
packages/ui-components/
├── src/
│   ├── TraceWaterfall/     # Timing waterfall visualization
│   ├── JsonViewer/         # JSON tree viewer
│   ├── DiffViewer/         # Side-by-side diff
│   ├── MetricsCard/        # Cost, latency, tokens
│   └── ObservationTree/    # Nested observation tree
└── package.json
```

**Strategy**: Headless components that can be wrapped for Vue/React:
- Debug UI: Wraps as Vue components
- Production UI: Wraps as React components
- Desktop App: Reuses Vue wrappers

---

## Development Workflow

### Debug UI Development

```bash
# Terminal 1: Start backend in local mode
cargo run --bin llmtrace -- local \
  --listen ipc:///tmp/llmtrace.ipc \
  --storage /tmp/llmtrace.db \
  --ui-port 3000 \
  --plugins-dir ./plugins

# Terminal 2: Develop debug UI
cd ui/debugger
npm run dev  # Vite dev server on :5173, proxies API to :3000
```

### Production UI Development

```bash
# Terminal 1: Start backend in cloud mode
cargo run --bin llmtrace -- cloud \
  --listen tcp://0.0.0.0:9001 \
  --storage clickhouse://localhost:9000/llmtrace \
  --ui-port 3001 \
  --auth-enabled

# Terminal 2: Develop production UI
cd ui/production
npm run dev  # Nuxt dev server on :3001
```

### Desktop App Development

```bash
# Terminal 1: Start backend in local mode
cargo run --bin llmtrace -- local \
  --listen ipc:///tmp/llmtrace.ipc \
  --storage /tmp/llmtrace.db \
  --ui-port 0  # No web UI

# Terminal 2: Develop desktop app
cd ui/desktop
npm run tauri dev  # Tauri dev mode
```

---

## Backend UI Serving Strategy

The Rust backend serves different UIs based on mode:

```rust
// src/modes/local.rs
pub async fn start_ui_server(&self) -> Result<(), Error> {
    // Serve debug UI static files
    let ui_path = "./ui/debugger/dist";
    // ... serve on ui_port
}

// src/modes/cloud.rs
pub async fn start_ui_server(&self) -> Result<(), Error> {
    // Serve production UI static files
    let ui_path = "./ui/production/.output";
    // ... serve on ui_port with auth middleware
}
```

**Build artifacts**:
- Debug UI: `ui/debugger/dist/` (Vite build)
- Production UI: `ui/production/.output/` (Nuxt build)

**Distribution**:
- Binary includes both UIs as embedded assets (using `include_dir!`)
- Mode determines which UI to serve

---

## Implementation Phases

### Phase 1: Split Existing Debug UI ✅ (Current)
- [x] Document UI architecture
- [ ] Keep existing `ui/debugger/` as-is
- [ ] Create `packages/api-client/` shared library
- [ ] Update debug UI to use shared client

### Phase 2: Bootstrap Production UI 🔲 (Next)
- [x] Create `ui/production/` with Nuxt 3
- [x] Set up authentication foundation (@sidebase/nuxt-auth)
- [ ] Implement multi-tenant project selection
- [ ] Create basic dashboard with real data
- [ ] Migrate trace list/detail views
- [ ] Configure backend to serve production UI in cloud mode

### Phase 3: Shared Components 🔲
- [ ] Create `packages/ui-components/`
- [ ] Extract TraceWaterfall as headless component
- [ ] Extract JsonViewer as headless component
- [ ] Extract DiffViewer as headless component
- [ ] Create Vue wrappers for debug UI
- [ ] Create React wrappers for production UI

### Phase 4: VS Code Extension 🔲
- [ ] Create `extensions/vscode/`
- [ ] Implement CodeLens for LLM calls
- [ ] Add hover tooltips with trace data
- [ ] Integrate trace replay command
- [ ] Add golden test runner

### Phase 5: Desktop Application 🔲
- [ ] Create `ui/desktop/` with Tauri
- [ ] Reuse debug UI Vue components
- [ ] Add system tray integration
- [ ] Add native notifications
- [ ] Add offline support

### Phase 6: Mobile Application 🔲
- [ ] Research React Native vs Flutter
- [ ] Create `ui/mobile/`
- [ ] Implement read-only trace viewing
- [ ] Add push notifications
- [ ] Add alert management

---

## Key Principles

1. **Shared Backend API**: All UIs consume the same HTTP API
2. **No Multi-tenancy in Debug UI**: Local mode is single-user, no auth, no projects
3. **Multi-tenancy Only in Production UI**: Cloud mode requires auth, projects, RBAC
4. **Code Reuse**: Share API client and headless components
5. **Optimized UX**: Each surface optimized for its use case
6. **Progressive Enhancement**: Start with web UIs, add native later

---

## Technology Choices

### Debug UI (Web)
- **Vue 3**: Reactive, lightweight, great DevTools
- **Vite**: Instant HMR, fast builds
- **TailwindCSS**: Utility-first styling
- **Skeleton UI**: Beautiful component library

### Production UI (Web)
- **Vue 3**: Same framework as debug UI for consistency
- **Nuxt 3**: SSR, auto-imports, file-based routing
- **TailwindCSS**: Consistent styling with debug UI
- **Nuxt UI**: Beautiful, accessible component library
- **@sidebase/nuxt-auth**: Production-ready authentication

### VS Code Extension
- **TypeScript**: Type safety for VS Code API
- **Shared API Client**: Reuse logic

### Desktop App
- **Tauri**: Native performance, small binary
- **Vue 3**: Reuse debug UI components
- **Shared API Client**: Same as web UIs

### Shared Packages
- **TypeScript**: All shared code
- **Headless Components**: Framework-agnostic

---

## Directory Structure

```
llmtrace/
├── ui/
│   ├── debugger/              # Vue.js debug UI (local mode)
│   │   ├── src/
│   │   │   ├── components/
│   │   │   ├── views/
│   │   │   ├── router/
│   │   │   └── composables/
│   │   ├── package.json
│   │   └── vite.config.ts
│   │
│   ├── production/            # Nuxt 3 production UI (cloud mode)
│   │   ├── pages/
│   │   │   ├── auth/         # Auth routes
│   │   │   ├── dashboard.vue
│   │   │   ├── projects/
│   │   │   └── index.vue
│   │   ├── components/
│   │   ├── composables/
│   │   ├── package.json
│   │   └── nuxt.config.ts
│   │
│   └── desktop/               # Tauri desktop app (future)
│       ├── src-tauri/         # Rust backend
│       ├── src/               # Vue frontend (reuse debugger)
│       └── package.json
│
├── extensions/
│   ├── vscode/                # VS Code extension
│   │   ├── src/
│   │   ├── package.json
│   │   └── extension.ts
│   │
│   └── intellij/              # IntelliJ plugin (future)
│
├── packages/
│   ├── api-client/            # Shared API client
│   │   ├── src/
│   │   │   ├── client.ts
│   │   │   ├── types.ts
│   │   │   └── index.ts
│   │   └── package.json
│   │
│   └── ui-components/         # Shared headless components
│       ├── src/
│       │   ├── TraceWaterfall/
│       │   ├── JsonViewer/
│       │   └── DiffViewer/
│       └── package.json
│
└── src/                       # Rust backend
    ├── modes/
    │   ├── local.rs           # Serves debug UI
    │   ├── agent.rs           # No UI
    │   └── cloud.rs           # Serves production UI
    └── ...
```

---

*Last Updated*: 2025-11-06
*Version*: 1.0.0

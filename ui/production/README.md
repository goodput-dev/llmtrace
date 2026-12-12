# LLMTrace Production UI (Nuxt 3)

Multi-tenant production observability platform for LLMTrace built with Nuxt 3 and Vue 3.

## Features

- **Authentication**: Nuxt Auth with email, GitHub, Google
- **Multi-tenancy**: Project-based isolation
- **Real-time**: Live trace monitoring
- **Analytics**: Cost tracking, performance metrics
- **Team Collaboration**: Sharing, comments, alerts
- **Consistent Stack**: Vue 3 across debug and production UIs

## Technology Stack

- **Framework**: Nuxt 3 (Vue 3, Auto-imports, File-based routing)
- **Language**: TypeScript
- **Styling**: TailwindCSS + Nuxt UI
- **Auth**: @sidebase/nuxt-auth
- **State**: Pinia + VueUse
- **API Client**: TanStack Vue Query
- **Backend API**: LLMTrace Rust (http://localhost:3000)

## Why Nuxt over Next.js?

- **Consistency**: Same framework (Vue) as debug UI
- **Code Sharing**: Easier to share components between UIs
- **Developer Efficiency**: One framework to master
- **Auto-imports**: Better DX with auto-imported composables
- **File-based Routing**: Simpler than React's routing

## Getting Started

### Prerequisites

- Node.js >=20.0.0
- PostgreSQL (for auth database)
- LLMTrace backend running in cloud mode

### Installation

```bash
# Install dependencies
npm install

# Set up environment variables
cp .env.example .env
# Edit .env with your configuration

# Start development server
npm run dev
```

The production UI will be available at http://localhost:3001

### Backend Connection

The UI expects the LLMTrace Rust backend to be running:

```bash
# In the main project directory
cargo run --bin llmtrace -- cloud \
  --listen tcp://0.0.0.0:9001 \
  --storage clickhouse://localhost:9000/llmtrace \
  --ui-port 3001 \
  --auth-enabled
```

## Development

```bash
# Development server with hot reload
npm run dev

# Type checking
npm run type-check

# Linting
npm run lint

# Build for production
npm run build

# Preview production build
npm run preview
```

## Project Structure

```
ui/production/
├── app.vue                # Root component
├── nuxt.config.ts         # Nuxt configuration
├── assets/
│   └── css/
│       └── main.css       # Global styles
├── components/            # Vue components
│   └── DashboardNav.vue
├── pages/                 # File-based routes
│   ├── index.vue         # Home page
│   ├── auth/
│   │   └── login.vue     # Login page
│   ├── dashboard.vue     # Dashboard
│   ├── projects/         # Projects routes
│   ├── traces/           # Traces routes
│   ├── tests/            # Tests routes
│   ├── analytics/        # Analytics routes
│   └── settings/         # Settings routes
├── composables/          # Auto-imported composables
├── stores/               # Pinia stores
├── middleware/           # Route middleware
├── plugins/              # Nuxt plugins
├── server/               # Server routes (API)
└── package.json
```

## Environment Variables

See `.env.example` for all configuration options:

- `LLMTRACE_API_URL`: Backend API URL
- `NEXTAUTH_URL`: Frontend URL
- `NEXTAUTH_SECRET`: Session secret
- `DATABASE_URL`: PostgreSQL connection string
- `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`: OAuth providers

## Authentication

Currently supports:

1. **Email/Password**: Credentials provider (development only)
2. **GitHub OAuth**: Configure in GitHub Developer Settings
3. **Google OAuth**: Configure in Google Cloud Console

Production setup requires configuring OAuth providers and database.

## Multi-tenancy

Multi-tenant architecture:

- Users belong to organizations
- Organizations have projects
- Projects contain traces
- RBAC for project access control

## API Integration

The UI communicates with the Rust backend via REST API:

```typescript
// Example API calls
GET /api/traces?project_id=xxx
GET /api/traces/:id
POST /api/observations/:id/replay
GET /api/stream/traces (SSE)
```

## Code Sharing with Debug UI

Both UIs use Vue 3, enabling easy component sharing:

```
packages/ui-components/  # Shared components
├── TraceWaterfall.vue
├── JsonViewer.vue
└── DiffViewer.vue
```

## Next Steps

- [ ] Implement authentication middleware
- [ ] Set up Pinia stores for state management
- [ ] Create API composables for backend communication
- [ ] Build project management pages
- [ ] Implement trace list and detail views
- [ ] Add real-time trace streaming with SSE
- [ ] Implement cost tracking dashboard
- [ ] Add alert configuration
- [ ] Build team management features
- [ ] Share components with debug UI

## License

MIT

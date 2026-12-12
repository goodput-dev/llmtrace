# Multi-Tenancy Quick Start Guide

**Status:** Phase 1 Complete (Authentication & Admin API)
**Ready for:** Testing and Phase 2 Implementation

---

## 🚀 Quick Start (5 Minutes)

### 1. Setup PostgreSQL

```bash
# Create database
createdb llmtrace_tenants

# Run migration
psql llmtrace_tenants < migrations/postgresql/001_initial_multi_tenancy.sql

# Verify (should see 5 tables)
psql llmtrace_tenants -c "\dt"
```

### 2. Start LLMTrace with Multi-Tenancy

```bash
# Build
cargo build --release

# Start in cloud mode with authentication
./target/release/llmtrace cloud \
  --storage clickhouse://localhost:9000/llmtrace \
  --postgres-url postgres://localhost/llmtrace_tenants \
  --auth-enabled true \
  --ui-port 8080
```

### 3. Create Your First Tenant

```bash
# Create tenant
curl -X POST http://localhost:8080/admin/tenants \
  -H "Content-Type: application/json" \
  -d '{
    "name": "Acme Corporation",
    "slug": "acme",
    "email": "admin@acme.com"
  }'
```

**Response:**
```json
{
  "success": true,
  "tenant_id": "550e8400-e29b-41d4-a716-446655440000",
  "api_key": "llm_prod_a1b2c3d4e5f6g7h8i9j0k1l2m3n4o5p6",
  "message": "Tenant created successfully. IMPORTANT: Save the API key!"
}
```

**⚠️ IMPORTANT:** Save the API key - it's only shown once!

### 4. Make Authenticated Request

```bash
# Replace <api_key> with the key from step 3
curl http://localhost:8080/traces \
  -H "Authorization: Bearer llm_prod_a1b2c3d4e5f6g7h8i9j0k1l2m3n4o5p6"
```

---

## 📚 Common Operations

### Create Additional API Keys

```bash
curl -X POST http://localhost:8080/admin/tenants/<tenant_id>/api-keys \
  -H "Content-Type: application/json" \
  -d '{
    "name": "Production API Key",
    "environment": "prod",
    "scopes": ["read", "write"]
  }'
```

### List All Tenants

```bash
curl http://localhost:8080/admin/tenants
```

### Get Tenant Usage

```bash
curl http://localhost:8080/admin/tenants/<tenant_id>/usage
```

### Update Tenant Quotas

```bash
curl -X POST http://localhost:8080/admin/tenants/<tenant_id>/quotas \
  -H "Content-Type: application/json" \
  -d '{
    "max_traces_per_month": 500000,
    "max_storage_gb": 50.0
  }'
```

### Suspend Tenant

```bash
curl -X POST http://localhost:8080/admin/tenants/<tenant_id>/suspend
```

### Revoke API Key

```bash
curl -X POST http://localhost:8080/admin/api-keys/<key_id>/revoke
```

---

## 🔑 API Key Format

API keys follow this format:
```
llm_<environment>_<32_random_chars>

Examples:
  llm_prod_a1b2c3d4e5f6g7h8i9j0k1l2m3n4o5p6
  llm_test_x9y8z7w6v5u4t3s2r1q0p9o8n7m6l5k4
  llm_dev_9z8y7x6w5v4u3t2s1r0q9p8o7n6m5l4k3
```

---

## 🛡️ Authentication

All API requests (except `/health`) require authentication:

```bash
curl http://localhost:8080/<endpoint> \
  -H "Authorization: Bearer <your_api_key>"
```

---

## 📊 Default Quotas

New tenants automatically get these quotas:

| Quota | Default Value |
|-------|---------------|
| Traces per month | 100,000 |
| Observations per month | 500,000 |
| Storage | 10 GB |
| API calls per day | 100,000 |
| API calls per month | 1,000,000 |
| Retention period | 90 days |

**NULL values = Unlimited**

---

## 🎯 API Scopes

API keys can have these scopes:

- `read` - View traces, observations, etc.
- `write` - Create/update traces, observations, etc.
- `admin` - Full access including tenant management

Default scopes for new keys: `["read", "write"]`

---

## 🔍 Tenant Statuses

| Status | Description |
|--------|-------------|
| `active` | Normal operation |
| `trial` | Trial period (can set `trial_ends_at`) |
| `suspended` | Temporarily disabled |
| `deleted` | Soft-deleted (can restore) |

---

## 📈 Usage Statistics

Track monthly usage per tenant:

```bash
curl http://localhost:8080/admin/tenants/<tenant_id>/usage
```

**Response:**
```json
{
  "tenant_id": "550e8400-e29b-41d4-a716-446655440000",
  "month": "2025-11",
  "traces_count": 12543,
  "observations_count": 45621,
  "storage_gb": 2.34,
  "api_calls_count": 156789
}
```

---

## 🏗️ Database Schema

### Tables Created:

1. **`tenants`** - Customer accounts
2. **`tenant_quotas`** - Resource limits (auto-created via trigger)
3. **`tenant_usage`** - Monthly usage tracking
4. **`api_keys`** - API key management (supports rotation)
5. **`audit_log`** - Complete audit trail

---

## 🧪 Testing the Default Admin Tenant

The migration creates a default admin tenant for testing:

```bash
# Default tenant credentials
Tenant ID: 00000000-0000-0000-0000-000000000001
Slug: admin
API Key: admin-key-change-in-prod (CHANGE THIS IN PRODUCTION!)

# Test with default tenant
curl http://localhost:8080/traces \
  -H "Authorization: Bearer admin-key-change-in-prod"
```

**⚠️ PRODUCTION:** Delete or change the default admin tenant before going live!

---

## 🐛 Troubleshooting

### Authentication Fails

**Error:** `401 Unauthorized - Invalid API key`

**Solutions:**
- Verify API key format (must start with `llm_` and be 40+ chars)
- Check tenant status is `active` not `suspended`
- Ensure API key hasn't expired
- Verify PostgreSQL connection

### Connection Error

**Error:** `Failed to connect to PostgreSQL`

**Solutions:**
- Verify PostgreSQL is running
- Check connection string format: `postgres://user:password@host/database`
- Ensure database exists: `createdb llmtrace_tenants`
- Run migration script

### Quota Exceeded

**Error:** `403 Forbidden - Quota exceeded`

**Solutions:**
- Check current usage: `GET /admin/tenants/:id/usage`
- Increase quota: `POST /admin/tenants/:id/quotas`
- Wait for next month (quotas reset monthly)

---

## 📖 Full Documentation

- **Implementation Status:** `docs/MULTI_TENANCY_IMPLEMENTATION.md`
- **Architecture Design:** `docs/MULTI_TENANCY_DESIGN.md`
- **Session Summary:** `docs/SESSION_MULTI_TENANCY_PHASE1.md`
- **Database Schema:** `migrations/postgresql/001_initial_multi_tenancy.sql`
- **Code:** `src/auth.rs` and `src/admin_api.rs`

---

## ⚡ Performance Tips

### Connection Pooling
```rust
// PostgreSQL pool configured with 20 max connections
// Adjust in src/modes/cloud.rs if needed
.max_connections(20)
```

### API Key Caching
- API key lookups query PostgreSQL on every request
- Consider adding Redis cache for production
- Last-used tracking is async (non-blocking)

### Quota Checking
- Quota checks query PostgreSQL before expensive operations
- Usage increments are async (fire-and-forget)
- Background job syncs accurate counts hourly (Phase 3)

---

## 🔐 Security Best Practices

1. **Never commit API keys** - Add to `.gitignore`
2. **Rotate keys regularly** - Use key rotation endpoints
3. **Use HTTPS in production** - Set up TLS config
4. **Monitor auth failures** - Check audit logs
5. **Set key expiration** - Use `expires_at` field
6. **Limit scopes** - Give minimum required permissions
7. **Delete test tenants** - Before production deployment

---

## 🎯 Production Checklist

- [ ] Change default admin API key
- [ ] Set up HTTPS/TLS
- [ ] Configure connection pool size
- [ ] Set up monitoring
- [ ] Enable audit logging
- [ ] Set appropriate quotas
- [ ] Test quota enforcement
- [ ] Load test authentication
- [ ] Set up backup for PostgreSQL
- [ ] Document API keys securely

---

## 🚀 Next: Phase 2 - Tenant Isolation

After testing Phase 1, next steps:

1. Create `TenantDatabase` wrapper
2. Add `tenant_id` to all database queries
3. Test cross-tenant data isolation
4. Implement quota enforcement
5. Add usage tracking background job

See `MULTI_TENANCY_IMPLEMENTATION.md` for detailed plan.

---

**Last Updated:** 2025-11-13
**Phase:** 1 of 3 Complete
**Status:** ✅ Ready for Testing

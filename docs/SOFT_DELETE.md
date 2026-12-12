# Soft Delete API Documentation

**Last Updated:** 2025-11-13
**Version:** 1.0

This document describes the REST API endpoints for soft delete, restore, and hard delete operations in LLMTrace.

---

## Table of Contents

- [Overview](#overview)
- [Authentication](#authentication)
- [Trace Endpoints](#trace-endpoints)
- [Observation Endpoints](#observation-endpoints)
- [Admin Endpoints](#admin-endpoints)
- [Error Handling](#error-handling)
- [Examples](#examples)

---

## Overview

The Soft Delete API provides recoverable deletion with full audit trails. Key features:

- **Soft Delete:** Mark records as deleted without removing them
- **Restore:** Recover soft-deleted records
- **Hard Delete:** Permanently remove soft-deleted records (admin only)
- **Query Deleted:** List all soft-deleted records
- **Audit Trail:** Track who deleted what and when

### Deletion Reasons

When soft-deleting, you can specify a reason:

- `UserRequested` - User explicitly requested deletion
- `RetentionPolicy` - Deleted by automated retention policy
- `GdprCompliance` - Deleted for GDPR/privacy compliance
- `AdminAction` - Deleted by admin

---

## Authentication

**Status:** Not yet implemented

Future versions will require:
- API key for all endpoints
- Admin role for hard delete endpoints (`/admin/*`)
- User/tenant isolation

For now, all endpoints are public.

---

## Trace Endpoints

### Get All Traces

Retrieve all active (non-deleted) traces.

```http
GET /traces
```

**Response:**
```json
[
  {
    "id": "trace-123",
    "name": "My Trace",
    "timestamp": "2024-01-15T10:30:00Z",
    "deleted_at": null,
    "deleted_by": null,
    "deletion_reason": null
  }
]
```

---

### Get Trace by ID

Retrieve a specific trace by ID.

```http
GET /traces/:trace_id
```

**Path Parameters:**
- `trace_id` (string, required) - The trace ID

**Response (200 OK):**
```json
{
  "id": "trace-123",
  "name": "My Trace",
  "timestamp": "2024-01-15T10:30:00Z",
  "deleted_at": null,
  "deleted_by": null,
  "deletion_reason": null
}
```

**Response (404 Not Found):**
```json
{
  "error": "Trace not found"
}
```

---

### Soft Delete Trace

Mark a trace as deleted without permanently removing it.

```http
POST /traces/:trace_id/soft-delete
```

**Path Parameters:**
- `trace_id` (string, required) - The trace ID to soft delete

**Request Body:**
```json
{
  "deleted_by": "user@example.com",
  "reason": "UserRequested"
}
```

**Request Fields:**
- `deleted_by` (string, required) - Email/ID of user deleting the trace
- `reason` (enum, optional) - Deletion reason (default: `UserRequested`)
  - `UserRequested`
  - `RetentionPolicy`
  - `GdprCompliance`
  - `AdminAction`

**Response (200 OK):**
```json
{
  "success": true,
  "message": "Trace soft-deleted successfully",
  "trace_id": "trace-123"
}
```

**Response (200 OK - Already Deleted):**
```json
{
  "success": true,
  "message": "Trace is already soft-deleted (idempotent)",
  "trace_id": "trace-123"
}
```

**Response (404 Not Found):**
```json
{
  "error": "Trace not found"
}
```

**Idempotency:** This endpoint is idempotent. Calling it multiple times on the same trace will not error.

---

### Restore Trace

Restore a soft-deleted trace.

```http
POST /traces/:trace_id/restore
```

**Path Parameters:**
- `trace_id` (string, required) - The trace ID to restore

**Response (200 OK):**
```json
{
  "success": true,
  "message": "Trace restored successfully",
  "trace_id": "trace-123"
}
```

**Response (200 OK - Not Deleted):**
```json
{
  "success": true,
  "message": "Trace is not deleted (idempotent)",
  "trace_id": "trace-123"
}
```

**Response (404 Not Found):**
```json
{
  "error": "Trace not found"
}
```

**Idempotency:** This endpoint is idempotent. Restoring a non-deleted trace will not error.

---

### Get Deleted Traces

Retrieve all soft-deleted traces.

```http
GET /traces/deleted?limit=100&deleted_before=2024-12-31T23:59:59Z
```

**Query Parameters:**
- `limit` (integer, optional) - Maximum number of results (default: 100)
- `deleted_before` (ISO 8601, optional) - Only return traces deleted before this time (default: now + 1 day)

**Response (200 OK):**
```json
[
  {
    "id": "trace-123",
    "name": "Deleted Trace",
    "timestamp": "2024-01-15T10:30:00Z",
    "deleted_at": "2024-01-20T14:00:00Z",
    "deleted_by": "user@example.com",
    "deletion_reason": "UserRequested"
  }
]
```

---

## Observation Endpoints

### Soft Delete Observation

Mark an observation as deleted.

```http
POST /observations/:observation_id/soft-delete
```

**Path Parameters:**
- `observation_id` (string, required) - The observation ID

**Request Body:**
```json
{
  "deleted_by": "user@example.com",
  "reason": "UserRequested"
}
```

**Response (200 OK):**
```json
{
  "success": true,
  "message": "Observation soft-deleted successfully",
  "trace_id": "obs-456"
}
```

---

### Restore Observation

Restore a soft-deleted observation.

```http
POST /observations/:observation_id/restore
```

**Path Parameters:**
- `observation_id` (string, required) - The observation ID

**Response (200 OK):**
```json
{
  "success": true,
  "message": "Observation restored successfully",
  "trace_id": "obs-456"
}
```

---

### Get Deleted Observations

Retrieve all soft-deleted observations.

```http
GET /observations/deleted?limit=100
```

**Query Parameters:**
- `limit` (integer, optional) - Maximum number of results (default: 100)
- `deleted_before` (ISO 8601, optional) - Only return observations deleted before this time

**Response (200 OK):**
```json
[
  {
    "id": "obs-456",
    "trace_id": "trace-123",
    "name": "Deleted Observation",
    "deleted_at": "2024-01-20T14:00:00Z",
    "deleted_by": "user@example.com",
    "deletion_reason": "RetentionPolicy"
  }
]
```

---

## Admin Endpoints

These endpoints require admin authentication (to be implemented).

### Hard Delete Trace

**WARNING:** Permanently deletes a trace. This operation cannot be undone.

```http
DELETE /admin/traces/:trace_id/hard-delete
```

**Path Parameters:**
- `trace_id` (string, required) - The trace ID

**Safety Check:** The trace must be soft-deleted first. You cannot hard delete an active trace.

**Response (200 OK):**
```json
{
  "success": true,
  "message": "Trace permanently deleted",
  "trace_id": "trace-123"
}
```

**Response (400 Bad Request - Not Soft Deleted):**
```json
{
  "error": "Cannot hard delete a trace that is not soft-deleted. Soft delete it first."
}
```

**Response (200 OK - Already Hard Deleted):**
```json
{
  "success": true,
  "message": "Trace not found (already deleted or never existed)",
  "trace_id": "trace-123"
}
```

**Idempotency:** This endpoint is idempotent. Hard deleting a non-existent trace will return success.

---

### Hard Delete Observation

Permanently delete an observation.

```http
DELETE /admin/observations/:observation_id/hard-delete
```

**Path Parameters:**
- `observation_id` (string, required) - The observation ID

**Response (200 OK):**
```json
{
  "success": true,
  "message": "Observation permanently deleted",
  "observation_id": "obs-456"
}
```

---

### Get Retention Stats

Get statistics about retention policy execution.

```http
GET /admin/retention/stats
```

**Response (200 OK):**
```json
{
  "traces_soft_deleted": 1250,
  "traces_hard_deleted": 500,
  "traces_exempted": 150,
  "observations_soft_deleted": 5000,
  "observations_hard_deleted": 2000,
  "execution_time_ms": 5432,
  "executed_at": "2024-01-20T02:00:00Z",
  "errors": []
}
```

**Status:** Placeholder - to be implemented

---

### Execute Retention Policy

Manually trigger retention policy execution.

```http
POST /admin/retention/execute
```

**Response (200 OK):**
```json
{
  "traces_soft_deleted": 125,
  "traces_hard_deleted": 50,
  "traces_exempted": 15,
  "observations_soft_deleted": 500,
  "observations_hard_deleted": 200,
  "execution_time_ms": 1234,
  "executed_at": "2024-01-20T14:30:00Z",
  "errors": []
}
```

**Status:** Placeholder - to be implemented

---

## Error Handling

All errors return a JSON response with an `error` field:

```json
{
  "error": "Error description"
}
```

### HTTP Status Codes

- `200 OK` - Success
- `400 Bad Request` - Invalid request (e.g., trying to hard delete an active trace)
- `404 Not Found` - Resource not found
- `500 Internal Server Error` - Server error

---

## Examples

### Example 1: Soft Delete a Trace

```bash
curl -X POST http://localhost:3000/traces/trace-123/soft-delete \
  -H "Content-Type: application/json" \
  -d '{
    "deleted_by": "alice@example.com",
    "reason": "UserRequested"
  }'
```

**Response:**
```json
{
  "success": true,
  "message": "Trace soft-deleted successfully",
  "trace_id": "trace-123"
}
```

---

### Example 2: List All Deleted Traces

```bash
curl http://localhost:3000/traces/deleted?limit=50
```

**Response:**
```json
[
  {
    "id": "trace-123",
    "name": "Old Trace",
    "deleted_at": "2024-01-20T14:00:00Z",
    "deleted_by": "alice@example.com",
    "deletion_reason": "UserRequested"
  },
  {
    "id": "trace-456",
    "name": "Expired Trace",
    "deleted_at": "2024-01-19T02:00:00Z",
    "deleted_by": "retention-policy",
    "deletion_reason": "RetentionPolicy"
  }
]
```

---

### Example 3: Restore a Deleted Trace

```bash
curl -X POST http://localhost:3000/traces/trace-123/restore
```

**Response:**
```json
{
  "success": true,
  "message": "Trace restored successfully",
  "trace_id": "trace-123"
}
```

---

### Example 4: Hard Delete (Admin Only)

```bash
curl -X DELETE http://localhost:3000/admin/traces/trace-123/hard-delete
```

**Response:**
```json
{
  "success": true,
  "message": "Trace permanently deleted",
  "trace_id": "trace-123"
}
```

---

## Integration with Frontend (Production UI)

### JavaScript/TypeScript Example

```typescript
// Soft delete a trace
async function softDeleteTrace(traceId: string, deletedBy: string) {
  const response = await fetch(`/traces/${traceId}/soft-delete`, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
    },
    body: JSON.stringify({
      deleted_by: deletedBy,
      reason: 'UserRequested',
    }),
  });

  if (!response.ok) {
    const error = await response.json();
    throw new Error(error.error);
  }

  return await response.json();
}

// Restore a trace
async function restoreTrace(traceId: string) {
  const response = await fetch(`/traces/${traceId}/restore`, {
    method: 'POST',
  });

  if (!response.ok) {
    const error = await response.json();
    throw new Error(error.error);
  }

  return await response.json();
}

// Get deleted traces
async function getDeletedTraces(limit: number = 100) {
  const response = await fetch(`/traces/deleted?limit=${limit}`);

  if (!response.ok) {
    const error = await response.json();
    throw new Error(error.error);
  }

  return await response.json();
}
```

---

## Next Steps

### For UI Integration (Production UI - Nuxt 3)

1. **Trace Detail Page:**
   - Add "Delete" button (soft delete)
   - Add "Restore" button (only show if deleted)
   - Show deletion metadata (deleted_at, deleted_by, reason)

2. **Deleted Traces View:**
   - Create `/traces/deleted` page
   - List all soft-deleted traces
   - Add "Restore" button for each trace
   - Filter by deletion reason, date range

3. **Admin Panel:**
   - Retention policy configuration
   - Manual retention execution
   - Retention stats dashboard
   - Hard delete interface (with confirmation)

### For Multi-Tenancy (Next Phase)

1. Add authentication middleware
2. Add tenant context to all requests
3. Filter queries by tenant_id
4. Add API key validation

---

## API Client Library (Future)

Consider creating an official client library:

```bash
npm install @llmtrace/client
```

```typescript
import { LLMTraceClient } from '@llmtrace/client';

const client = new LLMTraceClient({
  baseURL: 'http://localhost:3000',
  apiKey: 'your-api-key',
});

// Soft delete
await client.traces.softDelete('trace-123', {
  deletedBy: 'user@example.com',
  reason: 'UserRequested',
});

// Restore
await client.traces.restore('trace-123');

// Get deleted
const deleted = await client.traces.getDeleted({ limit: 100 });
```

---

## Changelog

### Version 1.0 (2025-01-13)

- Initial API implementation
- Trace soft delete/restore/hard delete
- Observation soft delete/restore/hard delete
- Query deleted records
- Admin endpoints (placeholders)

---

## Support

**Issues:** https://github.com/goodput-dev/llmtrace/issues
**Documentation:** `docs/RETENTION_POLICY_GUIDE.md`
**Tests:** `cargo test`

---

**Last Updated:** 2025-11-13
**Maintained By:** LLMTrace Team

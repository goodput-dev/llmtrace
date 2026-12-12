# UI Integration Guide - Soft Delete Features

**Last Updated:** 2025-11-13
**For:** Production UI (Nuxt 3)
**Version:** 1.0

This guide provides step-by-step instructions for integrating soft delete functionality into the LLMTrace Production UI.

---

## Table of Contents

- [Overview](#overview)
- [API Client Setup](#api-client-setup)
- [Component Examples](#component-examples)
- [Pages to Create](#pages-to-create)
- [State Management](#state-management)
- [Testing](#testing)

---

## Overview

### Features to Implement

1. **Trace Detail Page** - Add soft delete/restore buttons
2. **Deleted Traces Page** - List and restore deleted traces
3. **Admin Panel** - Retention policy settings
4. **Confirmation Dialogs** - Prevent accidental deletions
5. **Real-time Updates** - Update UI after soft delete/restore

### UI/UX Guidelines

- **Soft Delete** should require confirmation
- **Restore** should be one-click (already deleted, low risk)
- **Hard Delete** (admin only) should require double confirmation
- Show visual indicators for deleted traces (strikethrough, gray out, badge)
- Display deletion metadata (who, when, why)

---

## API Client Setup

### Create API Client Composable

Create `ui/production/composables/useTraceAPI.ts`:

```typescript
import { ref } from 'vue'

export interface SoftDeleteRequest {
  deleted_by: string
  reason?: 'UserRequested' | 'RetentionPolicy' | 'GdprCompliance' | 'AdminAction'
}

export interface SoftDeleteResponse {
  success: boolean
  message: string
  trace_id: string
}

export interface Trace {
  id: string
  name: string | null
  timestamp: string | null
  deleted_at: string | null
  deleted_by: string | null
  deletion_reason: string | null
  // ... other fields
}

export const useTraceAPI = () => {
  const config = useRuntimeConfig()
  const baseURL = config.public.apiBaseURL || 'http://localhost:3000'

  /**
   * Soft delete a trace
   */
  const softDeleteTrace = async (
    traceId: string,
    deletedBy: string,
    reason: SoftDeleteRequest['reason'] = 'UserRequested'
  ): Promise<SoftDeleteResponse> => {
    const response = await $fetch<SoftDeleteResponse>(
      `/traces/${traceId}/soft-delete`,
      {
        baseURL,
        method: 'POST',
        body: {
          deleted_by: deletedBy,
          reason,
        },
      }
    )
    return response
  }

  /**
   * Restore a soft-deleted trace
   */
  const restoreTrace = async (traceId: string): Promise<SoftDeleteResponse> => {
    const response = await $fetch<SoftDeleteResponse>(
      `/traces/${traceId}/restore`,
      {
        baseURL,
        method: 'POST',
      }
    )
    return response
  }

  /**
   * Get all deleted traces
   */
  const getDeletedTraces = async (limit: number = 100): Promise<Trace[]> => {
    const response = await $fetch<Trace[]>('/traces/deleted', {
      baseURL,
      query: {
        limit,
      },
    })
    return response
  }

  /**
   * Hard delete a trace (admin only)
   */
  const hardDeleteTrace = async (traceId: string): Promise<any> => {
    const response = await $fetch(`/admin/traces/${traceId}/hard-delete`, {
      baseURL,
      method: 'DELETE',
    })
    return response
  }

  return {
    softDeleteTrace,
    restoreTrace,
    getDeletedTraces,
    hardDeleteTrace,
  }
}
```

---

## Component Examples

### 1. Soft Delete Button Component

Create `ui/production/components/SoftDeleteButton.vue`:

```vue
<template>
  <div>
    <!-- Soft Delete Button -->
    <UButton
      v-if="!trace.deleted_at"
      color="red"
      variant="soft"
      icon="i-heroicons-trash"
      :loading="isDeleting"
      @click="showConfirmDialog = true"
    >
      Delete
    </UButton>

    <!-- Restore Button (if deleted) -->
    <UButton
      v-else
      color="green"
      variant="soft"
      icon="i-heroicons-arrow-path"
      :loading="isRestoring"
      @click="handleRestore"
    >
      Restore
    </UButton>

    <!-- Confirmation Dialog -->
    <UModal v-model="showConfirmDialog">
      <UCard>
        <template #header>
          <h3 class="text-lg font-semibold">Confirm Deletion</h3>
        </template>

        <div class="space-y-4">
          <p class="text-sm text-gray-600">
            Are you sure you want to delete this trace? You can restore it later.
          </p>

          <UFormGroup label="Deletion Reason" name="reason">
            <USelect
              v-model="deletionReason"
              :options="deletionReasons"
              placeholder="Select a reason"
            />
          </UFormGroup>

          <div class="bg-yellow-50 border border-yellow-200 rounded-md p-3">
            <p class="text-sm text-yellow-800">
              <strong>Note:</strong> This is a soft delete. The trace will be marked as deleted
              but can be restored from the "Deleted Traces" page.
            </p>
          </div>
        </div>

        <template #footer>
          <div class="flex justify-end gap-2">
            <UButton
              color="gray"
              variant="ghost"
              @click="showConfirmDialog = false"
            >
              Cancel
            </UButton>
            <UButton
              color="red"
              :loading="isDeleting"
              @click="handleSoftDelete"
            >
              Delete Trace
            </UButton>
          </div>
        </template>
      </UCard>
    </UModal>

    <!-- Success Toast -->
    <UNotifications />
  </div>
</template>

<script setup lang="ts">
import { ref } from 'vue'
import { useTraceAPI } from '~/composables/useTraceAPI'
import type { Trace } from '~/composables/useTraceAPI'

const props = defineProps<{
  trace: Trace
}>()

const emit = defineEmits<{
  deleted: []
  restored: []
}>()

const toast = useToast()
const { softDeleteTrace, restoreTrace } = useTraceAPI()

const showConfirmDialog = ref(false)
const isDeleting = ref(false)
const isRestoring = ref(false)
const deletionReason = ref('UserRequested')

const deletionReasons = [
  { label: 'User Requested', value: 'UserRequested' },
  { label: 'GDPR Compliance', value: 'GdprCompliance' },
  { label: 'Admin Action', value: 'AdminAction' },
]

const handleSoftDelete = async () => {
  isDeleting.value = true
  try {
    // Get current user (from auth context)
    const user = 'current-user@example.com' // TODO: Get from auth

    await softDeleteTrace(
      props.trace.id,
      user,
      deletionReason.value as any
    )

    toast.add({
      title: 'Trace Deleted',
      description: `Trace "${props.trace.name}" has been soft-deleted successfully.`,
      color: 'green',
    })

    showConfirmDialog.value = false
    emit('deleted')
  } catch (error: any) {
    toast.add({
      title: 'Deletion Failed',
      description: error.message || 'Failed to delete trace',
      color: 'red',
    })
  } finally {
    isDeleting.value = false
  }
}

const handleRestore = async () => {
  isRestoring.value = true
  try {
    await restoreTrace(props.trace.id)

    toast.add({
      title: 'Trace Restored',
      description: `Trace "${props.trace.name}" has been restored successfully.`,
      color: 'green',
    })

    emit('restored')
  } catch (error: any) {
    toast.add({
      title: 'Restore Failed',
      description: error.message || 'Failed to restore trace',
      color: 'red',
    })
  } finally {
    isRestoring.value = false
  }
}
</script>
```

---

### 2. Deleted Trace Badge Component

Create `ui/production/components/DeletedBadge.vue`:

```vue
<template>
  <div v-if="trace.deleted_at" class="inline-flex items-center gap-2">
    <UBadge color="red" variant="soft" size="sm">
      Deleted
    </UBadge>

    <UPopover>
      <template #trigger>
        <UButton
          icon="i-heroicons-information-circle"
          size="xs"
          variant="ghost"
          color="gray"
        />
      </template>

      <UCard class="w-80">
        <template #header>
          <h4 class="text-sm font-semibold">Deletion Information</h4>
        </template>

        <div class="space-y-2 text-sm">
          <div>
            <span class="text-gray-500">Deleted by:</span>
            <span class="ml-2 font-medium">{{ trace.deleted_by }}</span>
          </div>

          <div>
            <span class="text-gray-500">Deleted at:</span>
            <span class="ml-2 font-medium">{{ formatDate(trace.deleted_at) }}</span>
          </div>

          <div>
            <span class="text-gray-500">Reason:</span>
            <span class="ml-2 font-medium">{{ formatReason(trace.deletion_reason) }}</span>
          </div>
        </div>
      </UCard>
    </UPopover>
  </div>
</template>

<script setup lang="ts">
import { format } from 'date-fns'
import type { Trace } from '~/composables/useTraceAPI'

const props = defineProps<{
  trace: Trace
}>()

const formatDate = (date: string | null) => {
  if (!date) return 'Unknown'
  return format(new Date(date), 'MMM dd, yyyy HH:mm')
}

const formatReason = (reason: string | null) => {
  if (!reason) return 'Not specified'
  return reason.replace(/([A-Z])/g, ' $1').trim()
}
</script>
```

---

### 3. Deleted Traces List Page

Create `ui/production/pages/traces/deleted.vue`:

```vue
<template>
  <div class="container mx-auto px-4 py-8">
    <div class="mb-6 flex items-center justify-between">
      <div>
        <h1 class="text-3xl font-bold">Deleted Traces</h1>
        <p class="mt-2 text-gray-600">
          View and restore soft-deleted traces
        </p>
      </div>

      <UButton
        icon="i-heroicons-arrow-path"
        :loading="isRefreshing"
        @click="refreshData"
      >
        Refresh
      </UButton>
    </div>

    <!-- Filters -->
    <div class="mb-6 flex gap-4">
      <UInput
        v-model="searchQuery"
        icon="i-heroicons-magnifying-glass"
        placeholder="Search traces..."
        class="flex-1"
      />

      <USelect
        v-model="reasonFilter"
        :options="reasonFilterOptions"
        placeholder="Filter by reason"
        class="w-64"
      />
    </div>

    <!-- Loading State -->
    <div v-if="isLoading" class="flex justify-center py-12">
      <USkeleton class="h-32 w-full" />
    </div>

    <!-- Empty State -->
    <div
      v-else-if="filteredTraces.length === 0"
      class="flex flex-col items-center justify-center py-12 text-center"
    >
      <div class="text-gray-400">
        <Icon name="i-heroicons-inbox" class="h-16 w-16" />
      </div>
      <h3 class="mt-4 text-lg font-medium">No Deleted Traces</h3>
      <p class="mt-2 text-gray-600">
        All traces are active. Deleted traces will appear here.
      </p>
    </div>

    <!-- Traces Table -->
    <div v-else class="overflow-x-auto">
      <table class="w-full table-auto border-collapse">
        <thead>
          <tr class="border-b border-gray-200">
            <th class="px-4 py-3 text-left text-sm font-semibold">Trace</th>
            <th class="px-4 py-3 text-left text-sm font-semibold">Deleted By</th>
            <th class="px-4 py-3 text-left text-sm font-semibold">Deleted At</th>
            <th class="px-4 py-3 text-left text-sm font-semibold">Reason</th>
            <th class="px-4 py-3 text-right text-sm font-semibold">Actions</th>
          </tr>
        </thead>
        <tbody>
          <tr
            v-for="trace in filteredTraces"
            :key="trace.id"
            class="border-b border-gray-100 hover:bg-gray-50"
          >
            <td class="px-4 py-3">
              <NuxtLink
                :to="`/traces/${trace.id}`"
                class="font-medium text-blue-600 hover:underline"
              >
                {{ trace.name || trace.id }}
              </NuxtLink>
            </td>
            <td class="px-4 py-3 text-sm text-gray-600">
              {{ trace.deleted_by }}
            </td>
            <td class="px-4 py-3 text-sm text-gray-600">
              {{ formatDate(trace.deleted_at) }}
            </td>
            <td class="px-4 py-3">
              <UBadge color="gray" variant="soft" size="sm">
                {{ formatReason(trace.deletion_reason) }}
              </UBadge>
            </td>
            <td class="px-4 py-3 text-right">
              <UButton
                size="sm"
                color="green"
                variant="soft"
                icon="i-heroicons-arrow-path"
                :loading="restoringIds.has(trace.id)"
                @click="handleRestore(trace)"
              >
                Restore
              </UButton>
            </td>
          </tr>
        </tbody>
      </table>
    </div>

    <!-- Pagination -->
    <div v-if="filteredTraces.length > 0" class="mt-6 flex justify-center">
      <UPagination
        v-model="currentPage"
        :total="filteredTraces.length"
        :page-size="pageSize"
      />
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted } from 'vue'
import { format } from 'date-fns'
import { useTraceAPI } from '~/composables/useTraceAPI'
import type { Trace } from '~/composables/useTraceAPI'

definePageMeta({
  title: 'Deleted Traces',
  middleware: 'auth', // Require authentication
})

const toast = useToast()
const { getDeletedTraces, restoreTrace } = useTraceAPI()

const traces = ref<Trace[]>([])
const isLoading = ref(true)
const isRefreshing = ref(false)
const restoringIds = ref(new Set<string>())
const searchQuery = ref('')
const reasonFilter = ref('all')
const currentPage = ref(1)
const pageSize = 25

const reasonFilterOptions = [
  { label: 'All Reasons', value: 'all' },
  { label: 'User Requested', value: 'UserRequested' },
  { label: 'Retention Policy', value: 'RetentionPolicy' },
  { label: 'GDPR Compliance', value: 'GdprCompliance' },
  { label: 'Admin Action', value: 'AdminAction' },
]

const filteredTraces = computed(() => {
  let filtered = traces.value

  // Filter by search query
  if (searchQuery.value) {
    const query = searchQuery.value.toLowerCase()
    filtered = filtered.filter(
      (trace) =>
        trace.name?.toLowerCase().includes(query) ||
        trace.id.toLowerCase().includes(query)
    )
  }

  // Filter by reason
  if (reasonFilter.value !== 'all') {
    filtered = filtered.filter(
      (trace) => trace.deletion_reason === reasonFilter.value
    )
  }

  return filtered
})

const formatDate = (date: string | null) => {
  if (!date) return 'Unknown'
  return format(new Date(date), 'MMM dd, yyyy HH:mm')
}

const formatReason = (reason: string | null) => {
  if (!reason) return 'Not specified'
  return reason.replace(/([A-Z])/g, ' $1').trim()
}

const loadData = async () => {
  try {
    traces.value = await getDeletedTraces(1000) // Get last 1000 deleted traces
  } catch (error: any) {
    toast.add({
      title: 'Failed to Load',
      description: error.message || 'Failed to load deleted traces',
      color: 'red',
    })
  } finally {
    isLoading.value = false
    isRefreshing.value = false
  }
}

const refreshData = async () => {
  isRefreshing.value = true
  await loadData()
}

const handleRestore = async (trace: Trace) => {
  restoringIds.value.add(trace.id)
  try {
    await restoreTrace(trace.id)

    toast.add({
      title: 'Trace Restored',
      description: `Trace "${trace.name || trace.id}" has been restored successfully.`,
      color: 'green',
    })

    // Remove from list
    traces.value = traces.value.filter((t) => t.id !== trace.id)
  } catch (error: any) {
    toast.add({
      title: 'Restore Failed',
      description: error.message || 'Failed to restore trace',
      color: 'red',
    })
  } finally {
    restoringIds.value.delete(trace.id)
  }
}

onMounted(() => {
  loadData()
})
</script>
```

---

## Pages to Create

### 1. Trace Detail Page Enhancement

Update `ui/production/pages/traces/[id].vue` to include:

```vue
<template>
  <div class="container mx-auto px-4 py-8">
    <!-- Header with Delete/Restore Button -->
    <div class="mb-6 flex items-center justify-between">
      <div class="flex items-center gap-4">
        <h1 class="text-3xl font-bold">{{ trace.name || trace.id }}</h1>
        <DeletedBadge :trace="trace" />
      </div>

      <SoftDeleteButton
        :trace="trace"
        @deleted="handleDeleted"
        @restored="handleRestored"
      />
    </div>

    <!-- Rest of trace detail page -->
    <!-- ... -->
  </div>
</template>

<script setup lang="ts">
// Implementation similar to above examples
</script>
```

---

### 2. Admin Retention Settings Page

Create `ui/production/pages/admin/retention.vue`:

```vue
<template>
  <div class="container mx-auto px-4 py-8">
    <h1 class="mb-6 text-3xl font-bold">Retention Policy Settings</h1>

    <div class="grid grid-cols-1 gap-6 lg:grid-cols-2">
      <!-- Policy Configuration -->
      <UCard>
        <template #header>
          <h2 class="text-lg font-semibold">Configuration</h2>
        </template>

        <div class="space-y-4">
          <UFormGroup
            label="Soft Delete After (days)"
            description="Traces older than this will be soft-deleted"
          >
            <UInput v-model.number="policy.soft_delete_after_days" type="number" />
          </UFormGroup>

          <UFormGroup
            label="Hard Delete After (days)"
            description="Soft-deleted traces older than this will be permanently removed"
          >
            <UInput v-model.number="policy.hard_delete_after_days" type="number" />
          </UFormGroup>

          <UFormGroup label="Policy Status">
            <UToggle v-model="policy.enabled" label="Enable Retention Policy" />
          </UFormGroup>
        </div>

        <template #footer>
          <div class="flex justify-end">
            <UButton color="primary" @click="savePolicy">
              Save Configuration
            </UButton>
          </div>
        </template>
      </UCard>

      <!-- Retention Stats -->
      <UCard>
        <template #header>
          <h2 class="text-lg font-semibold">Execution Statistics</h2>
        </template>

        <div v-if="stats" class="space-y-3">
          <div class="flex justify-between">
            <span class="text-gray-600">Traces Soft-Deleted:</span>
            <span class="font-semibold">{{ stats.traces_soft_deleted }}</span>
          </div>
          <div class="flex justify-between">
            <span class="text-gray-600">Traces Hard-Deleted:</span>
            <span class="font-semibold">{{ stats.traces_hard_deleted }}</span>
          </div>
          <div class="flex justify-between">
            <span class="text-gray-600">Traces Exempted:</span>
            <span class="font-semibold">{{ stats.traces_exempted }}</span>
          </div>
          <div class="flex justify-between">
            <span class="text-gray-600">Last Execution:</span>
            <span class="font-semibold">{{ formatDate(stats.executed_at) }}</span>
          </div>
        </div>

        <template #footer>
          <UButton
            color="primary"
            variant="outline"
            :loading="isExecuting"
            @click="executePolicy"
          >
            Run Now
          </UButton>
        </template>
      </UCard>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref } from 'vue'

definePageMeta({
  title: 'Retention Policy',
  middleware: ['auth', 'admin'], // Require admin role
})

const policy = ref({
  soft_delete_after_days: 90,
  hard_delete_after_days: 30,
  enabled: true,
})

const stats = ref(null)
const isExecuting = ref(false)

// Implementation details...
</script>
```

---

## State Management

### Create Trace Store (Pinia)

Create `ui/production/stores/traces.ts`:

```typescript
import { defineStore } from 'pinia'
import { useTraceAPI } from '~/composables/useTraceAPI'
import type { Trace } from '~/composables/useTraceAPI'

export const useTracesStore = defineStore('traces', () => {
  const traces = ref<Trace[]>([])
  const deletedTraces = ref<Trace[]>([])
  const isLoading = ref(false)

  const { getDeletedTraces, softDeleteTrace, restoreTrace } = useTraceAPI()

  const loadDeletedTraces = async () => {
    isLoading.value = true
    try {
      deletedTraces.value = await getDeletedTraces()
    } finally {
      isLoading.value = false
    }
  }

  const softDelete = async (traceId: string, deletedBy: string) => {
    await softDeleteTrace(traceId, deletedBy)
    // Remove from active traces, add to deleted
    const trace = traces.value.find((t) => t.id === traceId)
    if (trace) {
      traces.value = traces.value.filter((t) => t.id !== traceId)
      deletedTraces.value.push(trace)
    }
  }

  const restore = async (traceId: string) => {
    await restoreTrace(traceId)
    // Remove from deleted, add back to active
    const trace = deletedTraces.value.find((t) => t.id === traceId)
    if (trace) {
      deletedTraces.value = deletedTraces.value.filter((t) => t.id !== traceId)
      traces.value.push(trace)
    }
  }

  return {
    traces,
    deletedTraces,
    isLoading,
    loadDeletedTraces,
    softDelete,
    restore,
  }
})
```

---

## Testing

### Unit Tests (Vitest)

Create `ui/production/composables/useTraceAPI.spec.ts`:

```typescript
import { describe, it, expect, vi, beforeEach } from 'vitest'
import { useTraceAPI } from './useTraceAPI'

describe('useTraceAPI', () => {
  beforeEach(() => {
    // Mock $fetch
    global.$fetch = vi.fn()
  })

  it('should soft delete a trace', async () => {
    const mockResponse = {
      success: true,
      message: 'Trace soft-deleted successfully',
      trace_id: 'trace-123',
    }

    vi.mocked(global.$fetch).mockResolvedValueOnce(mockResponse)

    const { softDeleteTrace } = useTraceAPI()
    const result = await softDeleteTrace('trace-123', 'user@example.com')

    expect(result).toEqual(mockResponse)
    expect(global.$fetch).toHaveBeenCalledWith(
      '/traces/trace-123/soft-delete',
      expect.objectContaining({
        method: 'POST',
        body: {
          deleted_by: 'user@example.com',
          reason: 'UserRequested',
        },
      })
    )
  })

  it('should restore a trace', async () => {
    const mockResponse = {
      success: true,
      message: 'Trace restored successfully',
      trace_id: 'trace-123',
    }

    vi.mocked(global.$fetch).mockResolvedValueOnce(mockResponse)

    const { restoreTrace } = useTraceAPI()
    const result = await restoreTrace('trace-123')

    expect(result).toEqual(mockResponse)
    expect(global.$fetch).toHaveBeenCalledWith(
      '/traces/trace-123/restore',
      expect.objectContaining({
        method: 'POST',
      })
    )
  })
})
```

---

## Deployment Checklist

### Before Deploying to Production

- [ ] Test all API endpoints with real backend
- [ ] Test soft delete/restore flows
- [ ] Test deleted traces page pagination
- [ ] Test filters and search
- [ ] Add proper error handling
- [ ] Add loading states for all async operations
- [ ] Test with different user roles (admin vs. regular user)
- [ ] Add confirmation dialogs for destructive operations
- [ ] Test on mobile devices (responsive design)
- [ ] Add analytics tracking for soft delete operations
- [ ] Update navigation menu to include "Deleted Traces" link
- [ ] Add tooltips for better UX
- [ ] Test accessibility (keyboard navigation, screen readers)

---

## Next Steps

1. **Implement components** from examples above
2. **Test with backend** - ensure API responses match expectations
3. **Add authentication** - integrate with @sidebase/nuxt-auth
4. **Add role-based access** - restrict admin endpoints
5. **Implement real-time updates** - WebSocket or polling for live updates
6. **Add analytics** - track usage of soft delete features
7. **Create admin dashboard** - retention stats visualization

---

## Support

**API Documentation:** `docs/API_SOFT_DELETE.md`
**Backend Code:** `src/api.rs`
**Issues:** https://github.com/goodput-dev/llmtrace/issues

---

**Last Updated:** 2025-11-13
**Maintained By:** LLMTrace Team

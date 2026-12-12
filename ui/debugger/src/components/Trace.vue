<template>
  <div>
    <table class="table-auto w-full">
      <thead>
        <tr>
          <th class="px-4 py-2">Name</th>
          <th class="px-4 py-2">Timestamp</th>
          <th class="px-4 py-2">Environment</th>
          <th class="px-4 py-2">Tags</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="trace in traces" :key="trace.id">
          <td class="border px-4 py-2">{{ trace.name }}</td>
          <td class="border px-4 py-2">{{ trace.timestamp }}</td>
          <td class="border px-4 py-2">{{ trace.environment }}</td>
          <td class="border px-4 py-2">{{ trace.tags.join(', ') }}</td>
        </tr>
      </tbody>
    </table>
  </div>
</template>

<script setup lang="ts">
import { ref } from 'vue';

const traces = ref([
  {
    id: '1',
    name: 'trace1',
    timestamp: '2025-09-18T12:00:00Z',
    environment: 'development',
    tags: ['tag1', 'tag2'],
  },
  {
    id: '2',
    name: 'trace2',
    timestamp: '2025-09-18T12:05:00Z',
    environment: 'production',
    tags: ['tag3', 'tag4'],
  },
]);
</script>

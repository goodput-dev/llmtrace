<template>
  <div>
    <NuxtPage />
  </div>
</template>

<script setup lang="ts">
// Global app setup
useHead({
  titleTemplate: (titleChunk) => {
    return titleChunk ? `${titleChunk} - LLMTrace` : 'LLMTrace - Production Observability'
  },
})
</script>

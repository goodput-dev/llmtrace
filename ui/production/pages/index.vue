<template>
  <div class="flex min-h-screen items-center justify-center bg-gradient-to-br from-blue-50 to-indigo-100 dark:from-gray-900 dark:to-gray-800">
    <div class="text-center">
      <h1 class="text-4xl font-bold text-gray-900 dark:text-white">
        LLMTrace
      </h1>
      <p class="mt-4 text-lg text-gray-600 dark:text-gray-400">
        Production Observability Platform
      </p>

      <div class="mt-8 space-x-4">
        <UButton
          to="/auth/login"
          size="lg"
          color="primary"
        >
          Sign In
        </UButton>

        <UButton
          to="/dashboard"
          size="lg"
          variant="outline"
        >
          Dashboard
        </UButton>
      </div>

      <div class="mt-12 rounded-lg bg-white p-6 shadow-xl dark:bg-gray-800">
        <h2 class="text-xl font-semibold text-gray-900 dark:text-white">
          Getting Started
        </h2>
        <p class="mt-2 text-gray-600 dark:text-gray-400">
          Configure your LLMTrace backend in cloud mode
        </p>
        <pre class="mt-4 rounded-md bg-gray-900 p-4 text-left text-sm text-green-400">
llmtrace cloud \
  --listen tcp://0.0.0.0:9001 \
  --storage clickhouse://localhost:9000/llmtrace \
  --ui-port 3001
        </pre>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
definePageMeta({
  layout: false,
})
</script>

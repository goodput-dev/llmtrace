// https://nuxt.com/docs/api/configuration/nuxt-config
export default defineNuxtConfig({
  compatibilityDate: '2024-04-01',

  devtools: { enabled: true },

  devServer: {
    port: 3001,
  },

  modules: [
    '@nuxt/ui',
    '@pinia/nuxt',
    '@vueuse/nuxt',
  ],

  // API proxy to Rust backend
  nitro: {
    devProxy: {
      '/api': {
        target: process.env.LLMTRACE_API_URL || 'http://localhost:3000/api',
        changeOrigin: true,
      },
    },
  },

  // Runtime config
  runtimeConfig: {
    // Public keys (exposed to client)
    public: {
      apiBase: process.env.LLMTRACE_API_URL || 'http://localhost:3000',
      appName: 'LLMTrace',
      appVersion: '0.1.0',
    },
  },

  // TypeScript configuration
  typescript: {
    strict: true,
    typeCheck: true,
  },

  // CSS configuration
  css: ['~/assets/css/main.css'],

  // App configuration
  app: {
    head: {
      title: 'LLMTrace - Production Observability',
      meta: [
        { charset: 'utf-8' },
        { name: 'viewport', content: 'width=device-width, initial-scale=1' },
        {
          name: 'description',
          content: 'Multi-tenant LLM observability platform for production monitoring'
        },
      ],
    },
  },
})

<template>
  <div class="flex min-h-screen items-center justify-center bg-gradient-to-br from-blue-50 to-indigo-100 dark:from-gray-900 dark:to-gray-800">
    <div class="w-full max-w-md">
      <UCard>
        <template #header>
          <div class="text-center">
            <h1 class="text-3xl font-bold text-gray-900 dark:text-white">
              LLMTrace
            </h1>
            <p class="mt-2 text-sm text-gray-600 dark:text-gray-400">
              Production Observability Platform
            </p>
          </div>
        </template>

        <UForm :state="form" @submit="handleSubmit" class="space-y-6">
          <UFormGroup label="Email" name="email" required>
            <UInput
              v-model="form.email"
              type="email"
              placeholder="you@example.com"
              size="lg"
            />
          </UFormGroup>

          <UFormGroup label="Password" name="password" required>
            <UInput
              v-model="form.password"
              type="password"
              placeholder="••••••••"
              size="lg"
            />
          </UFormGroup>

          <UAlert
            v-if="error"
            color="red"
            variant="soft"
            :title="error"
          />

          <UButton
            type="submit"
            block
            size="lg"
            :loading="loading"
          >
            {{ loading ? 'Signing in...' : 'Sign in' }}
          </UButton>
        </UForm>

        <template #footer>
          <div>
            <div class="relative">
              <div class="absolute inset-0 flex items-center">
                <div class="w-full border-t border-gray-300 dark:border-gray-600" />
              </div>
              <div class="relative flex justify-center text-sm">
                <span class="bg-white px-2 text-gray-500 dark:bg-gray-800 dark:text-gray-400">
                  Or continue with
                </span>
              </div>
            </div>

            <div class="mt-6 grid grid-cols-2 gap-3">
              <UButton
                variant="outline"
                block
                @click="signInWithGithub"
              >
                GitHub
              </UButton>
              <UButton
                variant="outline"
                block
                @click="signInWithGoogle"
              >
                Google
              </UButton>
            </div>
          </div>
        </template>
      </UCard>
    </div>
  </div>
</template>

<script setup lang="ts">
definePageMeta({
  layout: false,
})

const form = reactive({
  email: '',
  password: '',
})

const loading = ref(false)
const error = ref('')

async function handleSubmit() {
  loading.value = true
  error.value = ''

  try {
    // TODO: Implement authentication
    console.log('Signing in with:', form)

    // Simulate API call
    await new Promise(resolve => setTimeout(resolve, 1000))

    // Redirect to dashboard
    navigateTo('/dashboard')
  } catch (e: any) {
    error.value = e.message || 'Invalid email or password'
  } finally {
    loading.value = false
  }
}

function signInWithGithub() {
  console.log('Sign in with GitHub')
  // TODO: Implement GitHub OAuth
}

function signInWithGoogle() {
  console.log('Sign in with Google')
  // TODO: Implement Google OAuth
}
</script>

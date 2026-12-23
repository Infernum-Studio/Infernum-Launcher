import { defineStore } from 'pinia'
import { ref } from 'vue'
import { errorKey } from '@/i18n'
import { api, toAppError, type DiscordSession } from '@/api/tauri'

export const useDiscordStore = defineStore('discord', () => {
  const session = ref<DiscordSession | null>(null)
  const waiting = ref(false)
  const loaded = ref(false)
  const problem = ref<string | null>(null)
  let attempt = 0


  async function login() {
    const mine = ++attempt
    waiting.value = true
    problem.value = null
    let failed: string | null = null
    try {
      const outcome = await api.discordLogin()
      if (outcome.status === 'loggedIn') session.value = outcome.session
      else if (outcome.status === 'denied') failed = 'accounts.discordDenied'
      else if (outcome.status === 'timedOut') failed = 'accounts.discordTimedOut'
    } catch (err) {
      failed = errorKey(toAppError(err).code)
    }
    if (mine !== attempt) return
    waiting.value = false
    problem.value = failed
  }

  return {
    session,
    waiting,
    loaded,
    problem,
    login,
    load: async () => {
      try {
        session.value = await api.discordSession()
      } finally {
        loaded.value = true
      }
    },
    cancel: () => api.discordCancelLogin(),
    logout: async () => {
      await api.discordLogout()
      session.value = null
    },
  }
})

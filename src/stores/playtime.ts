import { defineStore } from 'pinia'
import { ref } from 'vue'
import { api, listenTo, type Playtime } from '@/api/tauri'

export const usePlaytimeStore = defineStore('playtime', () => {
  const minutes = ref<Playtime>({})

  const played = (accountId: string | null, eventId: string) =>
    (accountId && minutes.value[accountId]?.[eventId]) || 0

  async function load() {
    await listenTo.playtime((m) => (minutes.value = m))
    minutes.value = await api.playtimeList()
  }

  return { played, load }
})

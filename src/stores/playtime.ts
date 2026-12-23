import { defineStore } from 'pinia'
import { ref } from 'vue'
import { api, listenTo } from '@/api/tauri'

export const usePlaytimeStore = defineStore('playtime', () => {
  const minutes = ref<Record<string, number>>({})

  async function load() {
    await listenTo.playtime((m) => (minutes.value = m))
    minutes.value = await api.playtimeList()
  }

  return { minutes, load }
})

import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { api, type InfernumEvent, type NewsItem } from '@/api/tauri'

const seenKey = (eventId: string) => `news-seen:${eventId}`

function readSeen(eventId: string): string[] {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(seenKey(eventId)) ?? '[]')
    return Array.isArray(saved) ? saved : []
  } catch {
    return []
  }
}

export const useNewsStore = defineStore('news', () => {
  const eventId = ref<string | null>(null)
  const items = ref<NewsItem[]>([])
  const failed = ref(false)
  const seen = ref<string[]>([])
  const unread = computed(() => items.value.some((n) => !seen.value.includes(n.id)))
  let loaded: string | null = null
  let latest = 0

  /** Se llama en cada actualización de los eventos, y solo carga si algo ha cambiado */
  async function sync(event: InfernumEvent | null) {
    if (event?.id !== eventId.value) {
      eventId.value = event?.id ?? null
      items.value = []
      failed.value = false
      seen.value = event ? readSeen(event.id) : []
      loaded = null
    }
    const version = event?.newsSha512 ?? ''
    const mine = ++latest
    if (!event || loaded === version) return
    try {
      const list = await api.newsList(event.id)
      if (mine !== latest) return
      items.value = list
      failed.value = false
      loaded = version
    } catch {
      if (mine === latest) failed.value = true
    }
  }

  function markSeen() {
    if (!eventId.value || !unread.value) return
    seen.value = items.value.map((n) => n.id)
    try {
      localStorage.setItem(seenKey(eventId.value), JSON.stringify(seen.value))
    } catch {
      // El aviso vuelve a salir al reiniciar
    }
  }

  return { eventId, items, failed, unread, sync, markSeen }
})

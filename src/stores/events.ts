import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { api, listenTo, toAppError, type AppError, type EventsList, type InfernumEvent } from '@/api/tauri'

export const useEventsStore = defineStore('events', () => {
  const events = ref<InfernumEvent[]>([])
  const offline = ref(false)
  const loading = ref(false)
  const error = ref<AppError | null>(null)
  let refreshing = false

  async function load() {
    loading.value = true
    error.value = null
    try {
      const cached = await api.eventsList(false)
      if (cached.events.length) events.value = cached.events
      const fresh = await api.eventsList(true)
      events.value = fresh.events
      offline.value = fresh.offline
    } catch (err) {
      error.value = toAppError(err)
    } finally {
      loading.value = false
    }
  }

  function apply(list: EventsList) {
    events.value = list.events
    offline.value = list.offline
    error.value = null
  }

  async function refresh() {
    if (loading.value || refreshing) return
    refreshing = true
    try {
      apply(await api.eventsList(true))
    } catch (err) {
      error.value = toAppError(err)
    } finally {
      refreshing = false
    }
  }

  async function keepFresh() {
    await listenTo.events(apply)
    document.addEventListener('visibilitychange', () => {
      if (!document.hidden) void refresh()
    })
  }

  const byId = (id: string) => events.value.find((e) => e.id === id)

  const defaultEvent = computed(
    () =>
      events.value.find((e) => e.status === 'live') ??
      events.value.find((e) => e.status === 'testing') ??
      events.value[0] ??
      null,
  )
  const selectedId = ref<string | null>(null)
  const selected = computed(() => (selectedId.value && byId(selectedId.value)) || defaultEvent.value)
  function select(id: string) {
    selectedId.value = id
  }

  return { events, offline, loading, error, load, refresh, keepFresh, byId, selected, select }
})

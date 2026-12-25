import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { api, listenTo, toAppError, type AppError, type EventsList, type InfernumEvent } from '@/api/tauri'

export const useEventsStore = defineStore('events', () => {
  const events = ref<InfernumEvent[]>([])
  const offline = ref(false)
  const loading = ref(false)
  const error = ref<AppError | null>(null)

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

  const keepFresh = () =>
    Promise.all([listenTo.events(apply), listenTo.outdated((err) => (error.value = err))])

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

  return { events, offline, loading, error, load, keepFresh, byId, selected, select }
})

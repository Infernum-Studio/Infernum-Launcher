<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import AppBackdrop from './components/AppBackdrop.vue'
import WindowControls from './components/WindowControls.vue'
import Sidebar from './components/Sidebar.vue'
import ErrorDialog from './components/ErrorDialog.vue'
import QuarantineDialog from './components/QuarantineDialog.vue'
import CrashDialog from './components/CrashDialog.vue'
import { useSettingsStore } from './stores/settings'
import { useAccountsStore } from './stores/accounts'
import { useEventsStore } from './stores/events'
import { useLaunchStore } from './stores/launch'
import { useNewsStore } from './stores/news'
import { usePlaytimeStore } from './stores/playtime'
import { useErrorsStore } from './stores/errors'
import { useDiscordStore } from './stores/discord'
import { watchWindowFocus } from './focus'

const router = useRouter()
const route = useRoute()
const settings = useSettingsStore()
const accounts = useAccountsStore()
const events = useEventsStore()
const launch = useLaunchStore()
const errors = useErrorsStore()
const discord = useDiscordStore()
const news = useNewsStore()
const playtime = usePlaytimeStore()
const ready = ref(false)

watch(() => events.selected, news.sync)

onMounted(async () => {
  watchWindowFocus().catch(errors.report)
  try {
    await Promise.all([settings.load(), accounts.load(), launch.listenAll()])
    if (!settings.settings?.onboardingDone) await router.replace('/welcome')
    events.load()
    events.keepFresh().catch(errors.report)
    playtime.load().catch(errors.report)
    discord.load().catch(errors.report)
  } catch (err) {
    errors.report(err)
  } finally {
    ready.value = true
  }
})
</script>

<template>
  <AppBackdrop :dim-bottom="route.name === 'home' || route.name === 'event' || route.name === 'welcome'" />
  <div class="relative z-10 flex h-full">
    <Sidebar v-if="ready && settings.settings?.onboardingDone" />
    <div class="relative flex min-w-0 flex-1 flex-col">
      <div class="absolute inset-x-0 top-0 z-30 flex h-14 items-center justify-end pr-4" data-tauri-drag-region>
        <WindowControls />
      </div>
      <main v-if="ready" class="min-h-0 flex-1 overflow-y-auto">
        <RouterView />
      </main>
    </div>
  </div>
  <ErrorDialog :error="errors.current" @close="errors.clear()" />
  <QuarantineDialog />
  <CrashDialog />
</template>


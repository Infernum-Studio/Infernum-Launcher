<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Check } from '@lucide/vue'
import RamSlider from '@/components/RamSlider.vue'
import ToggleSwitch from '@/components/ToggleSwitch.vue'
import SettingRow from '@/components/SettingRow.vue'
import { useSettingsStore } from '@/stores/settings'
import { useEventsStore } from '@/stores/events'
import { useErrorsStore } from '@/stores/errors'
import { api, toAppError, type SettingsPatch } from '@/api/tauri'
import { errorKey } from '@/i18n'

const store = useSettingsStore()
const events = useEventsStore()
const errors = useErrorsStore()

const ram = ref(store.settings?.ramMb ?? 2048)
const jvmArgs = ref(store.settings?.jvmArgs ?? '')
const jvmError = ref<string | null>(null)
const saved = ref(false)
let ramTimer: ReturnType<typeof setTimeout> | undefined
let savedTimer: ReturnType<typeof setTimeout> | undefined

async function save(patch: SettingsPatch) {
  await store.update(patch)
  saved.value = true
  clearTimeout(savedTimer)
  savedTimer = setTimeout(() => (saved.value = false), 1400)
}

watch(ram, (value) => {
  clearTimeout(ramTimer)
  ramTimer = setTimeout(() => save({ ramMb: value }).catch(errors.report), 350)
})

const toggle = (key: 'closeOnLaunch' | 'discordRpc' | 'logReports' | 'newsNotifications') =>
  computed({
    get: () => store.settings?.[key] ?? false,
    set: (value: boolean) => save({ [key]: value }).catch(errors.report),
  })
const closeOnLaunch = toggle('closeOnLaunch')
const discordRpc = toggle('discordRpc')
const logReports = toggle('logReports')
const newsNotifications = toggle('newsNotifications')

async function saveJvmArgs() {
  jvmError.value = null
  try {
    await save({ jvmArgs: jvmArgs.value })
  } catch (err) {
    jvmError.value = errorKey(toAppError(err).code)
  }
}

const checking = ref(false)
const update = ref<Awaited<ReturnType<typeof api.updateCheck>>>()

async function checkUpdate() {
  checking.value = true
  update.value = undefined
  try {
    update.value = await api.updateCheck()
  } catch (err) {
    errors.report(err)
  } finally {
    checking.value = false
  }
}

function installUpdate() {
  const action = update.value?.manual ? api.openLink('downloads') : api.updateRestart()
  action.catch(errors.report)
}
</script>

<template>
  <div v-if="store.settings && store.system" class="mx-auto max-w-3xl px-8 pt-16 pb-10">
    <div class="flex items-end justify-between">
      <h1 class="font-display text-[2.6rem] leading-none font-semibold uppercase">{{ $t('settings.title') }}</h1>
      <Transition name="fade">
        <span v-if="saved" class="flex items-center gap-1.5 text-sm text-ok">
          <Check :size="16" :stroke-width="1.8" absolute-stroke-width aria-hidden="true" />
          {{ $t('settings.saved') }}
        </span>
      </Transition>
    </div>

    <div class="glass mt-8 rounded-2xl px-7">
      <SettingRow :title="$t('settings.ram')">
        <RamSlider
          v-model="ram"
          :min="store.system.minRamMb"
          :max="store.system.maxRamMb"
          :total="store.system.totalRamMb"
          :warn-below="events.selected?.ram?.minMb"
        />
      </SettingRow>

      <SettingRow :title="$t('settings.whilePlaying')">
        <div class="-my-3 divide-y divide-white/6">
          <ToggleSwitch v-model="closeOnLaunch" :label="$t('settings.closeOnLaunch')" />
          <ToggleSwitch v-model="discordRpc" :label="$t('settings.discordRpc')" />
          <ToggleSwitch v-model="newsNotifications" :label="$t('settings.newsNotifications')" :hint="$t('settings.newsNotificationsHint')" />
          <ToggleSwitch v-model="logReports" :label="$t('settings.logReports')" :hint="$t('settings.logReportsHint')" />
        </div>
      </SettingRow>

      <SettingRow :title="$t('settings.jvmArgs')" :hint="$t('settings.jvmArgsHint')">
        <div class="flex gap-2">
          <input id="jvm" v-model="jvmArgs" class="field font-mono text-xs" spellcheck="false" placeholder="-XX:+UseG1GC" :aria-label="$t('settings.jvmArgs')" />
          <button class="btn-ghost shrink-0" @click="saveJvmArgs">{{ $t('common.save') }}</button>
        </div>
        <p v-if="jvmError" class="mt-2 text-xs text-danger">{{ $t(jvmError) }}</p>
      </SettingRow>

      <SettingRow :title="$t('settings.folders')">
        <div class="flex flex-wrap gap-2">
          <button class="btn-ghost" @click="api.openFolder('instances').catch(errors.report)">{{ $t('event.openGameFolder') }}</button>
          <button v-if="events.selected" class="btn-ghost" @click="api.openFolder('logs', events.selected.id).catch(errors.report)">{{ $t('event.openLogs') }}</button>
          <button class="btn-ghost" @click="api.openFolder('launcherLogs').catch(errors.report)">{{ $t('settings.launcherLogs') }}</button>
        </div>
      </SettingRow>

      <SettingRow :title="$t('update.title')">
        <div class="flex flex-wrap items-center gap-x-4 gap-y-2">
          <button v-if="update" class="btn-primary" @click="installUpdate">
            {{ $t(update.manual ? 'update.download' : 'update.install') }}
          </button>
          <button v-else class="btn-ghost" :disabled="checking" @click="checkUpdate">
            {{ $t(checking ? 'update.checking' : 'update.check') }}
          </button>
          <p class="text-sm text-muted" role="status">
            <template v-if="update">{{ $t('update.available', { version: update.version }) }}</template>
            <template v-else-if="update === null">{{ $t('update.upToDate') }}</template>
          </p>
        </div>
      </SettingRow>
    </div>

    <footer class="mt-6 flex items-start justify-between gap-6 text-xs leading-relaxed text-faint">
      <p>
        © 2026 Infernum Studios<br />
        {{ $t('settings.notAffiliated') }}
      </p>
      <p class="shrink-0">{{ $t('settings.version', { version: store.system.version }) }}</p>
    </footer>
  </div>
</template>

<style scoped>
.fade-enter-active,
.fade-leave-active {
  transition: opacity 0.2s;
}
.fade-enter-from,
.fade-leave-to {
  opacity: 0;
}
</style>

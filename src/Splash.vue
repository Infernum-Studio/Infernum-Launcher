<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { X } from '@lucide/vue'
import { api, toAppError, type AppError, type UpdateStatus } from './api/tauri'
import { errorText } from './i18n'
import icon from '../src-tauri/icons/128x128@2x.png'

const status = ref<UpdateStatus>({ state: 'checking' })
const error = ref<AppError | null>(null)
const win = getCurrentWindow()

async function run() {
  error.value = null
  status.value = { state: 'checking' }
  try {
    await api.updateRun((s) => (status.value = s))
  } catch (err) {
    error.value = toAppError(err)
  }
}

function download() {
  api.openLink('downloads').catch((err) => (error.value = toAppError(err)))
}

onMounted(run)
</script>

<template>
  <main class="relative flex h-full flex-col items-center justify-center gap-6 px-8 text-center" data-tauri-drag-region>
    <button
      class="absolute top-2 right-2 grid h-8 w-9 place-items-center rounded-lg text-muted hover:bg-accent hover:text-white"
      :title="$t('titlebar.close')"
      :aria-label="$t('titlebar.close')"
      @click="win.close()"
    >
      <X :size="13" :stroke-width="1.3" absolute-stroke-width aria-hidden="true" />
    </button>
    <img :src="icon" alt="" draggable="false" class="pointer-events-none h-28 w-28" />

    <div v-if="error" class="flex flex-col items-center gap-4" role="alert">
      <div>
        <p class="font-semibold">{{ $t('update.failed') }}</p>
        <p class="mt-1 text-sm text-muted">{{ errorText(error) }}</p>
        <p class="mt-2 text-sm text-muted">{{ $t('update.failedHint') }}</p>
      </div>
      <div class="flex gap-2">
        <button class="btn-primary" @click="run">{{ $t('common.retry') }}</button>
        <button class="btn-ghost" @click="download">{{ $t('update.manualDownload') }}</button>
      </div>
    </div>

    <div v-else-if="status.state === 'manual'" class="flex flex-col items-center gap-4" role="status">
      <div>
        <p class="font-semibold">{{ $t('update.manual', { version: status.version }) }}</p>
        <p class="mt-1 text-sm text-muted">{{ $t('update.manualHint') }}</p>
      </div>
      <button class="btn-primary" @click="download">{{ $t('update.download') }}</button>
    </div>

    <div v-else class="w-full">
      <p class="text-sm text-muted" role="status">
        {{ 'version' in status ? $t(`update.${status.state}`, { version: status.version }) : $t('update.checking') }}
      </p>
      <div
        class="mt-4 h-1 overflow-hidden rounded-full bg-panel-2"
        :class="{ invisible: status.state !== 'downloading' }"
      >
        <div
          class="h-full bg-ember transition-[width]"
          :style="{ width: `${status.state === 'downloading' ? status.percent : 0}%` }"
        />
      </div>
    </div>
  </main>
</template>

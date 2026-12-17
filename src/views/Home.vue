<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute } from 'vue-router'
import { ChevronUp } from '@lucide/vue'
import SkinViewer from '@/components/SkinViewer.vue'
import ErrorDialog from '@/components/ErrorDialog.vue'
import DiscordRequiredDialog from '@/components/DiscordRequiredDialog.vue'
import Modal from '@/components/Modal.vue'
import { useEventsStore } from '@/stores/events'
import { useLaunchStore } from '@/stores/launch'
import { useAccountsStore } from '@/stores/accounts'
import { useSettingsStore } from '@/stores/settings'
import { useSkinStore } from '@/stores/skin'
import { useErrorsStore } from '@/stores/errors'
import { api, eventName } from '@/api/tauri'
import { gb } from '@/format'

const events = useEventsStore()
const launch = useLaunchStore()
const accounts = useAccountsStore()
const settings = useSettingsStore()
const skin = useSkinStore()
const errors = useErrorsStore()
const { locale, t } = useI18n()
const route = useRoute()

watch(
  () => [route.name, route.params.id] as const,
  ([name, id]) => {
    if (name === 'event' && typeof id === 'string') events.select(id)
  },
  { immediate: true },
)

const newsOpen = ref(false)
const event = computed(() => events.selected)
const title = computed(() => (event.value ? eventName(event.value, locale.value) : null))

const accent = computed(() => {
  const a = event.value?.art.accent
  return a && /^#[0-9a-f]{6}$/i.test(a) ? a : null
})

const isThisEvent = computed(() => !!event.value && launch.eventId === event.value.id)
const phase = computed(() => (isThisEvent.value ? launch.phase : 'idle'))
const busy = computed(() => ['checking', 'installing', 'launching', 'cancelling'].includes(phase.value))
const playLabel = computed(() => {
  if (event.value?.status === 'ended') return 'play.ended'
  if (!accounts.active) return 'play.noAccount'
  return {
    idle: 'play.play',
    checking: 'play.checking',
    installing: 'play.installing',
    launching: 'play.launching',
    cancelling: 'play.cancelling',
    running: 'play.running',
  }[phase.value]
})
const playDisabled = computed(
  () =>
    !event.value ||
    event.value.status === 'ended' ||
    !accounts.active ||
    (launch.phase !== 'idle' && !isThisEvent.value) ||
    busy.value,
)
const lowRam = computed(() => {
  const min = event.value?.ram?.minMb
  const ram = settings.settings?.ramMb ?? 0
  return min && ram < min ? { ram: gb(ram), min: gb(min) } : null
})
const stepText = computed(() =>
  launch.step === 'minecraft' && launch.detail
    ? t('progress.minecraftLoader', { loader: launch.detail })
    : t(`progress.${launch.step}`, { loader: launch.detail }),
)
const error = computed(() => (!launch.eventId || isThisEvent.value ? launch.error : null))

const canCancel = computed(() => phase.value === 'checking' || phase.value === 'installing')
const confirming = ref<'install' | 'game' | null>(null)
watch(phase, (p) => {
  const valid = confirming.value === 'install' ? canCancel.value : p === 'running'
  if (!valid) confirming.value = null
})
const confirmText = computed(() =>
  confirming.value === 'install'
    ? { title: 'play.cancelTitle', body: 'play.cancelBody', confirm: 'play.cancelConfirm', close: 'play.cancelKeep' }
    : { title: 'play.stopTitle', body: 'play.stopBody', confirm: 'play.stopConfirm', close: 'common.cancel' },
)

function play() {
  if (!event.value) return
  if (phase.value === 'idle') launch.play(event.value.id)
  else if (phase.value === 'running') confirming.value = 'game'
}

function confirmStop() {
  if (!confirming.value) return
  confirming.value = null
  launch.stop().catch(errors.report)
}

</script>

<template>
  <div class="relative flex h-full flex-col" :style="accent ? { '--event-accent': accent } : {}">
    <div class="relative flex min-h-0 flex-1">
      <section class="z-10 flex min-w-0 flex-1 flex-col justify-center pt-12 pr-6 pb-6 pl-[9%]">
        <template v-if="event">
          <img v-if="event.art.logo" :src="event.art.logo" :alt="title ?? event.id" class="max-h-40 max-w-[min(520px,100%)] object-contain object-left" />
          <h1 v-else class="title font-display">{{ title ?? '' }}</h1>
          <p v-if="event.status === 'ended'" class="mt-4 text-sm text-muted">{{ $t('home.endedHint') }}</p>
          <p v-if="lowRam" class="mt-6 max-w-sm text-xs text-warn">{{ $t('event.ramBelowMin', lowRam) }}</p>
        </template>

        <p v-else-if="events.loading && !events.events.length" class="title font-display text-faint">{{ $t('common.loading') }}</p>

        <div v-else-if="events.error" class="max-w-md">
          <h1 class="title stacked font-display text-muted">
            <span v-for="w in $t('home.loadFailedTitle').split(' ')" :key="w" class="block">{{ w }}</span>
          </h1>
          <p class="mt-4 text-sm text-muted">{{ $t('home.loadFailed') }}</p>
          <button class="text-action mt-8" @click="events.load()">{{ $t('common.retry') }}</button>
        </div>

        <div v-else class="max-w-md">
          <h1 class="title stacked font-display text-muted">
            <span v-for="w in $t('home.noEventsTitle').split(' ')" :key="w" class="block">{{ w }}</span>
          </h1>
          <p class="mt-4 text-sm text-muted">{{ $t('home.noEvents') }}</p>
          <button class="text-action mt-8" @click="api.openLink('discord').catch(errors.report)">{{ $t('home.joinDiscord') }}</button>
        </div>
      </section>

      <section v-if="accounts.active && skin.skin" class="relative flex w-[300px] shrink-0 items-end justify-center max-[960px]:hidden">
        <div class="pedestal" />
        <SkinViewer :data-url="skin.skin.dataUrl" :slim="skin.skin.slim" :width="260" :height="390" class="relative" />
      </section>
    </div>

    <footer class="relative z-20 grid h-[92px] shrink-0 grid-cols-[1fr_auto_1fr] items-center px-[9%] max-[960px]:h-auto max-[960px]:min-h-[92px] max-[960px]:grid-cols-[auto_1fr] max-[960px]:py-5">
      <div class="min-w-0 pr-6 max-[960px]:col-span-2 max-[960px]:pr-0">
        <template v-if="isThisEvent && busy && launch.step">
          <div class="max-w-xs max-[960px]:mb-4 max-[960px]:max-w-none">
            <div class="mb-1.5 flex justify-between text-xs">
              <span class="truncate text-muted">{{ stepText }}</span>
              <span v-if="launch.percent !== null" class="tabular-nums">{{ Math.floor(launch.percent) }}%</span>
            </div>
            <div class="h-[3px] overflow-hidden rounded-full bg-white/10">
              <div v-if="launch.percent !== null" :key="launch.step" class="h-full rounded-full bg-ember transition-[width] duration-150 ease-linear" :style="{ width: `${launch.percent}%` }" />
              <div v-else class="indeterminate h-full w-1/4 rounded-full bg-ember" />
            </div>
            <button class="text-action mt-1.5 block !text-xl" :class="{ invisible: !canCancel }" @click="confirming = 'install'">{{ $t('common.cancel') }}</button>
          </div>
        </template>
        <p v-else-if="phase === 'running'" class="flex max-[960px]:mb-4 items-center gap-2 text-xs font-semibold tracking-wider text-muted uppercase">
          <span class="h-1.5 w-1.5 rounded-full bg-ok" />{{ $t('home.running') }}
        </p>
        <p v-else-if="event && events.offline" class="max-w-xs text-xs max-[960px]:mb-4 text-faint">{{ $t('home.offline') }}</p>
      </div>

      <button class="news flex flex-col items-center gap-1" :class="{ open: newsOpen }" @click="newsOpen = !newsOpen">
        <ChevronUp class="chev" :size="24" :stroke-width="1.8" absolute-stroke-width aria-hidden="true" />
        {{ $t('home.news') }}
      </button>

      <div class="flex items-center justify-end">
        <button class="play" :class="{ busy }" :disabled="playDisabled" @click="play">
          <span v-if="busy" class="spinner" />
          {{ $t(playLabel) }}
        </button>
      </div>

      <Transition name="pop">
        <section v-if="newsOpen" class="glass-strong absolute bottom-full left-1/2 z-30 mb-2 w-[min(520px,calc(100%-4rem))] -translate-x-1/2 rounded-2xl p-6">
          <h2 class="font-display text-2xl font-bold uppercase">{{ $t('home.news') }}</h2>
          <p class="mt-2 text-sm text-muted">{{ $t('home.noNews') }}</p>
        </section>
      </Transition>
    </footer>

    <ErrorDialog :error="error" @close="launch.error = null" />
    <DiscordRequiredDialog />
    <Modal :open="confirming !== null" :title="$t(confirmText.title)" :close-label="$t(confirmText.close)" @close="confirming = null">
      <p class="text-sm text-muted">{{ $t(confirmText.body) }}</p>
      <template #actions>
        <button class="btn-danger" @click="confirmStop">{{ $t(confirmText.confirm) }}</button>
      </template>
    </Modal>
  </div>
</template>

<style scoped>
.title {
  font-size: clamp(4rem, 9vw, 7.5rem);
  font-weight: 800;
  line-height: 0.86;
  letter-spacing: 0.005em;
  text-transform: uppercase;
  text-wrap: balance;
  color: var(--color-text);
  text-shadow: 0 6px 40px color-mix(in srgb, var(--event-accent, var(--color-glow)) 40%, transparent);
}
.stacked {
  display: inline-flex;
  flex-direction: column;
  align-items: center;
}
.text-action {
  font-family: var(--font-display);
  font-size: 1.5rem;
  font-weight: 600;
  letter-spacing: 0.06em;
  text-transform: uppercase;
  color: var(--color-text);
  text-shadow: 0 2px 12px rgb(0 0 0 / 0.5);
  transition: color 0.12s;
}
.text-action:hover {
  color: var(--color-ember-soft);
}
.pedestal {
  position: absolute;
  bottom: 34px;
  width: 210px;
  height: 36px;
  border-radius: 50%;
  background: radial-gradient(closest-side, color-mix(in srgb, var(--event-accent, var(--color-glow)) 45%, transparent), transparent);
}
.news {
  font-size: 13px;
  font-weight: 700;
  letter-spacing: 0.16em;
  text-transform: uppercase;
  color: var(--color-text);
  opacity: 0.85;
  transition: opacity 0.12s, color 0.12s;
}
.news:hover,
.news.open {
  opacity: 1;
  color: var(--color-ember);
}
.news .chev {
  transition: transform 0.18s;
}
.news.open .chev {
  transform: rotate(180deg);
}
.play {
  display: inline-flex;
  align-items: center;
  gap: 0.6rem;
  font-family: var(--font-display);
  font-size: 2.6rem;
  font-weight: 800;
  line-height: 1;
  letter-spacing: 0.04em;
  text-transform: uppercase;
  color: #fff;
  text-shadow: 0 2px 12px rgb(0 0 0 / 0.5);
  transition: color 0.12s, transform 0.08s;
}
.play:hover:not(:disabled) {
  color: var(--color-ember-soft);
}
.play:active:not(:disabled) {
  transform: translateY(1px);
}
.play:disabled {
  cursor: not-allowed;
  color: rgb(246 238 235 / 0.4);
  text-shadow: none;
}
.play.busy:disabled {
  cursor: default;
  color: var(--color-text);
  font-size: 1.6rem;
  text-shadow: none;
}
.spinner {
  width: 15px;
  height: 15px;
  border-radius: 50%;
  border: 2px solid rgb(255 255 255 / 0.25);
  border-top-color: currentColor;
  transform: rotate(var(--spin));
  animation: spin 0.8s linear infinite;
}
.indeterminate {
  animation: slide 1.2s ease-in-out infinite;
}

@property --spin {
  syntax: '<angle>';
  inherits: false;
  initial-value: 0deg;
}
@keyframes spin {
  to {
    --spin: 360deg;
  }
}
@keyframes slide {
  from {
    transform: translateX(-100%);
  }
  to {
    transform: translateX(400%);
  }
}
.pop-enter-active,
.pop-leave-active {
  transition: opacity 0.14s ease, transform 0.14s ease;
}
.pop-enter-from,
.pop-leave-to {
  opacity: 0;
}
</style>

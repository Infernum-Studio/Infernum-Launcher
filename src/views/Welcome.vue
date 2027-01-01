<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import RamSlider from '@/components/RamSlider.vue'
import AccountForm from '@/components/AccountForm.vue'
import AccountRow from '@/components/AccountRow.vue'
import MicrosoftLogin from '@/components/MicrosoftLogin.vue'
import SkinStage from '@/components/SkinStage.vue'
import { useSettingsStore } from '@/stores/settings'
import { useAccountsStore } from '@/stores/accounts'
import { useEventsStore } from '@/stores/events'
import { useErrorsStore } from '@/stores/errors'
import { useSkinStore } from '@/stores/skin'
import { eventName } from '@/api/tauri'
import { gb } from '@/format'

const router = useRouter()
const settings = useSettingsStore()
const accounts = useAccountsStore()
const events = useEventsStore()
const errors = useErrorsStore()
const skin = useSkinStore()
const { locale, t } = useI18n()

const step = ref<'account' | 'ram'>('account')
const nextButton = ref<HTMLButtonElement | null>(null)

const silhouette = (() => {
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = 64
  const ctx = canvas.getContext('2d')
  if (ctx) {
    ctx.fillStyle = '#1c1213'
    ctx.fillRect(0, 0, 64, 64)
  }
  return canvas.toDataURL()
})()
const model = computed(() => (accounts.active && skin.skin) || { dataUrl: silhouette, slim: false })

const body = ref<HTMLElement | null>(null)
const skinHeight = ref(0)
let observer: ResizeObserver | null = null
onMounted(() => {
  observer = new ResizeObserver(([entry]) => {
    skinHeight.value = Math.round(Math.min(760, entry.contentRect.height - 24))
  })
  if (body.value) observer.observe(body.value)
})
onBeforeUnmount(() => observer?.disconnect())

const ram = ref(settings.settings?.ramMb ?? 2048)
let ramTouched = false
const ramModel = computed({
  get: () => ram.value,
  set: (mb: number) => {
    ramTouched = true
    ram.value = mb
  },
})
const recommended = computed(() => events.selected?.ram?.recommendedMb ?? null)
watch(
  recommended,
  (mb) => {
    const max = settings.system?.maxRamMb
    if (mb && max && !ramTouched) ram.value = Math.max(ram.value, Math.min(mb, max))
  },
  { immediate: true },
)
const ramHint = computed(() => {
  const name = events.selected && eventName(events.selected, locale.value)
  return recommended.value && name
    ? t('welcome.ramEvent', { event: name, gb: gb(recommended.value) })
    : t('welcome.ramHint')
})

const choosing = ref(false)
const showForm = computed(() => !accounts.active || choosing.value)

function focusForm() {
  if (choosing.value) document.getElementById('nickname')?.focus()
}
function keepAccount() {
  choosing.value = false
  nextTick(() => nextButton.value?.focus())
}

watch(
  () => [accounts.activeId, accounts.accounts] as const,
  ([id, list], [prevId, prevList]) => {
    const added = list.length > prevList.length
    const picked = id !== prevId && list.some((a) => a.id === prevId)
    if (!list.length) choosing.value = false
    if (!accounts.active || !(added || picked || !prevId)) return
    choosing.value = false
    nextTick(() => nextButton.value?.focus())
  },
)

const saving = ref(false)
async function next() {
  if (step.value === 'account') {
    step.value = 'ram'
    return
  }
  saving.value = true
  try {
    await settings.update({ ramMb: ram.value, onboardingDone: true })
    await router.replace('/')
  } catch (err) {
    errors.report(err)
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <div class="welcome flex h-full flex-col">
    <header class="px-[9%] pt-8" data-tauri-drag-region>
      <div class="pointer-events-none font-display text-[26px] leading-none font-extrabold tracking-[0.06em]">INFERNUM</div>
      <div class="pointer-events-none mt-1 text-[11px] font-semibold tracking-[0.34em] text-muted">LAUNCHER</div>
    </header>

    <div ref="body" class="flex min-h-0 flex-1 overflow-y-auto">
      <div class="flex min-w-0 flex-1 flex-col justify-center py-6 pr-6 pl-[9%]">
        <Transition name="step" mode="out-in" @after-enter="focusForm">
          <section v-if="step === 'account' && !showForm && accounts.active" key="ready">
            <h1 class="title hello font-display">{{ $t('welcome.hello', { name: accounts.active.name }) }}</h1>
            <button class="link mt-5" @click="choosing = true">{{ $t('welcome.changeAccount') }}</button>
          </section>

          <section v-else-if="step === 'account'" key="account" class="max-w-3xl">
            <template v-if="choosing">
              <h1 class="title hello font-display">{{ $t('accounts.title') }}</h1>
              <button v-if="accounts.active" class="link mt-3" @click="keepAccount">
                {{ $t('welcome.keepAccount', { name: accounts.active.name }) }}
              </button>
            </template>
            <template v-else>
              <h1 class="title font-display">{{ $t('welcome.title') }}</h1>
              <p class="mt-5 max-w-sm text-base">{{ $t('welcome.accountHint') }}</p>
            </template>
            <div class="mt-6 max-w-sm">
              <div v-if="choosing && accounts.accounts.length" class="mb-6 flex flex-col gap-2">
                <AccountRow v-for="a in accounts.accounts" :key="a.id" :account="a" />
              </div>
              <template v-if="settings.system?.msaEnabled">
                <MicrosoftLogin />
                <label for="nickname" class="mt-6 mb-2 block text-sm text-muted">{{ $t('welcome.noPremium') }}</label>
              </template>
              <AccountForm input-id="nickname" />
            </div>
          </section>

          <section v-else key="ram" class="max-w-3xl">
            <h1 class="title font-display">{{ $t('welcome.ramTitle') }}</h1>
            <p class="mt-5 max-w-sm text-base">{{ ramHint }}</p>
            <RamSlider
              v-if="settings.system"
              v-model="ramModel"
              large
              class="mt-8 max-w-md"
              :min="settings.system.minRamMb"
              :max="settings.system.maxRamMb"
              :total="settings.system.totalRamMb"
            />
          </section>
        </Transition>
      </div>

      <SkinStage v-if="skinHeight >= 300" :data-url="model.dataUrl" :slim="model.slim" :height="skinHeight" class="max-[760px]:hidden" />
    </div>

    <footer class="flex h-[92px] shrink-0 items-center justify-between px-[9%]">
      <div>
        <button v-if="step === 'ram'" class="text-action" @click="step = 'account'">{{ $t('common.back') }}</button>
      </div>
      <div class="flex items-center justify-end gap-5">
        <p v-if="!accounts.active" id="next-hint" class="text-sm whitespace-nowrap text-muted max-[1000px]:hidden">{{ $t('welcome.needAccount') }}</p>
        <button
          ref="nextButton"
          class="play"
          :disabled="!accounts.active || saving"
          :aria-describedby="accounts.active ? undefined : 'next-hint'"
          @click="next"
        >
          {{ $t(step === 'ram' ? 'welcome.start' : 'common.next') }}
        </button>
      </div>
    </footer>
  </div>
</template>

<style scoped>
.welcome {
  --color-muted: rgb(246 238 235 / 0.75);
  --color-faint: rgb(246 238 235 / 0.62);
}
.title {
  font-size: clamp(3rem, 6.5vw, 7rem);
  font-weight: 800;
  line-height: 0.95;
  text-transform: uppercase;
  text-wrap: balance;
  overflow-wrap: anywhere;
}
.hello {
  font-size: clamp(2.25rem, 5vw, 6rem);
  line-height: 1.05;
}
.link {
  font-size: 0.875rem;
  font-weight: 500;
  color: var(--color-muted);
  text-underline-offset: 4px;
}
.link:hover {
  color: var(--color-text);
  text-decoration: underline;
}
.step-enter-active,
.step-leave-active {
  transition: opacity 0.16s ease;
}
.step-enter-from,
.step-leave-to {
  opacity: 0;
}
</style>

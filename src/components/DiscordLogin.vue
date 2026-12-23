<script setup lang="ts">
import IconDiscord from './icons/IconDiscord.vue'
import { useDiscordStore } from '@/stores/discord'
import { useErrorsStore } from '@/stores/errors'

const props = defineProps<{ inDialog?: boolean }>()
const discord = useDiscordStore()
const errors = useErrorsStore()

if (!discord.waiting) discord.problem = null

function login() {
  if (props.inDialog || !discord.waiting) void discord.login()
}
</script>

<template>
  <div>
    <div class="flex min-h-11 items-center gap-2">
      <button
        class="h-11 flex-1 focus-visible:-outline-offset-2 aria-disabled:pointer-events-none aria-disabled:opacity-60"
        :class="props.inDialog ? 'btn-danger' : 'btn-ghost'"
        :aria-disabled="discord.waiting && !props.inDialog"
        @click="login"
      >
        <IconDiscord class="h-4 w-4 shrink-0" :class="props.inDialog ? '' : 'text-[#5865F2]'" />
        {{ $t(!discord.waiting ? 'accounts.loginDiscord' : props.inDialog ? 'accounts.reopenDiscord' : 'accounts.waitingDiscord') }}
      </button>
      <button v-if="discord.waiting && !props.inDialog" class="btn-ghost h-11 focus-visible:-outline-offset-2" @click="discord.cancel().catch(errors.report)">
        {{ $t('common.cancel') }}
      </button>
    </div>
    <p v-if="discord.waiting && props.inDialog" role="status" class="mt-2 text-xs text-muted">{{ $t('accounts.waitingDiscord') }}</p>
    <p v-if="discord.problem" role="alert" class="mt-2 text-xs text-danger">{{ $t(discord.problem) }}</p>
  </div>
</template>

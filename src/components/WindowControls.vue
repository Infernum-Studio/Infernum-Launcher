<script setup lang="ts">
import { getCurrentWindow } from '@tauri-apps/api/window'
import { Minus, Square, X } from '@lucide/vue'

const win = getCurrentWindow()
</script>

<template>
  <div class="flex items-center">
    <button class="ctrl" :title="$t('titlebar.minimize')" :aria-label="$t('titlebar.minimize')" @click="win.minimize()">
      <Minus :size="12" :stroke-width="1.3" absolute-stroke-width aria-hidden="true" />
    </button>
    <button class="ctrl" :title="$t('titlebar.maximize')" :aria-label="$t('titlebar.maximize')" @click="win.toggleMaximize()">
      <Square :size="10" :stroke-width="1.3" absolute-stroke-width aria-hidden="true" />
    </button>
    <button class="ctrl close" :title="$t('titlebar.close')" :aria-label="$t('titlebar.close')" @click="win.close()">
      <X :size="12" :stroke-width="1.3" absolute-stroke-width aria-hidden="true" />
    </button>
  </div>
</template>

<style scoped>
.ctrl {
  display: grid;
  place-items: center;
  width: 38px;
  height: 30px;
  border-radius: 8px;
  color: rgb(246 238 235 / 0.55);
  transition: background 0.12s, color 0.12s;
}
.ctrl:hover {
  color: #fff;
  background: rgb(255 255 255 / 0.08);
}
.close:hover {
  background: var(--color-accent);
}
</style>

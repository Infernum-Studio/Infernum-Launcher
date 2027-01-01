<script setup lang="ts">
import SkinViewer from './SkinViewer.vue'

withDefaults(defineProps<{ dataUrl: string; slim: boolean; height?: number }>(), { height: 390 })
</script>

<template>
  <section class="relative flex shrink-0 items-end justify-center" :style="{ width: `${(height * 10) / 13}px` }">
    <div class="pedestal" />
    <SkinViewer :data-url="dataUrl" :slim="slim" :width="(height * 2) / 3" :height="height" class="relative" />
  </section>
</template>

<style scoped>
.pedestal {
  position: absolute;
  bottom: 8.7%;
  width: 70%;
  height: 36px;
  border-radius: 50%;
  background: radial-gradient(closest-side, color-mix(in srgb, var(--event-accent, var(--color-glow)) 45%, transparent), transparent);
}
</style>

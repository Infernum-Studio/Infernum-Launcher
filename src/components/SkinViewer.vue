<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { IdleAnimation, SkinViewer } from 'skinview3d'
import SkinHead from './SkinHead.vue'

const props = defineProps<{ dataUrl: string; slim: boolean; width?: number; height?: number }>()
const canvas = ref<HTMLCanvasElement | null>(null)
const failed = ref(false)
let viewer: SkinViewer | null = null
let dragging = false

function load() {
  viewer?.loadSkin(props.dataUrl, { model: props.slim ? 'slim' : 'default' })
}

onMounted(() => {
  if (!canvas.value) return
  try {
    viewer = new SkinViewer({
      canvas: canvas.value,
      width: props.width ?? 260,
      height: props.height ?? 380,
      zoom: 0.85,
      fov: 45,
    })
    if (!matchMedia('(prefers-reduced-motion: reduce)').matches) viewer.animation = new IdleAnimation()
    viewer.controls.enableZoom = false
    viewer.controls.enablePan = false
    viewer.camera.position.x = -20
    viewer.camera.lookAt(0, 0, 0)
    load()
    canvas.value.addEventListener('pointerdown', () => (dragging = true))
    canvas.value.addEventListener('pointermove', (e) => {
      if (!dragging || e.buttons) return
      dragging = false
      canvas.value?.dispatchEvent(new PointerEvent('pointercancel', { pointerId: e.pointerId }))
    })
    canvas.value.addEventListener('pointerup', () => (dragging = false))
  } catch {
    failed.value = true
  }
})

watch(() => [props.dataUrl, props.slim], load)
watch(
  () => [props.width, props.height] as const,
  ([width, height]) => viewer?.setSize(width ?? 260, height ?? 380),
)
onBeforeUnmount(() => viewer?.dispose())
</script>

<template>
  <SkinHead v-if="failed" :data-url="dataUrl" :size="128" />
  <canvas v-else ref="canvas" class="cursor-grab active:cursor-grabbing" />
</template>

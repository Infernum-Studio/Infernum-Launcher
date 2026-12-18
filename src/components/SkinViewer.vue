<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { IdleAnimation, SkinViewer } from 'skinview3d'
import SkinHead from './SkinHead.vue'

const props = defineProps<{ dataUrl: string; slim: boolean; width?: number; height?: number }>()
const canvas = ref<HTMLCanvasElement | null>(null)
const failed = ref(false)
let viewer: SkinViewer | null = null
let dragging = false

// 4 segundos después de mover la skin, vuelve a su sitio
const reduceMotion = matchMedia('(prefers-reduced-motion: reduce)').matches
let home = { theta: 0, phi: 0 }
let returnTimer: ReturnType<typeof setTimeout> | undefined
let frame = 0

function angles() {
  const p = viewer!.camera.position
  return { r: p.length(), theta: Math.atan2(p.x, p.z), phi: Math.acos(p.y / p.length()) }
}

function place(r: number, theta: number, phi: number) {
  viewer!.camera.position.set(r * Math.sin(phi) * Math.sin(theta), r * Math.cos(phi), r * Math.sin(phi) * Math.cos(theta))
  viewer!.camera.lookAt(0, 0, 0)
}

function goHome() {
  if (!viewer) return
  const from = angles()
  let dTheta = home.theta - from.theta
  dTheta = Math.atan2(Math.sin(dTheta), Math.cos(dTheta))
  const dPhi = home.phi - from.phi
  const start = performance.now()
  const step = (now: number) => {
    const t = reduceMotion ? 1 : Math.min(1, (now - start) / 800)
    const k = t < 0.5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2
    place(from.r, from.theta + dTheta * k, from.phi + dPhi * k)
    if (t < 1) frame = requestAnimationFrame(step)
  }
  frame = requestAnimationFrame(step)
}

function stopReturn() {
  clearTimeout(returnTimer)
  cancelAnimationFrame(frame)
}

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
    if (!reduceMotion) viewer.animation = new IdleAnimation()
    viewer.controls.enableZoom = false
    viewer.controls.enablePan = false
    viewer.camera.position.x = -20
    viewer.camera.lookAt(0, 0, 0)
    home = angles()
    viewer.controls.addEventListener('start', stopReturn)
    viewer.controls.addEventListener('end', () => {
      stopReturn()
      returnTimer = setTimeout(goHome, 4000)
    })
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
onBeforeUnmount(() => {
  stopReturn()
  viewer?.dispose()
})
</script>

<template>
  <SkinHead v-if="failed" :data-url="dataUrl" :size="128" />
  <canvas v-else ref="canvas" class="cursor-grab active:cursor-grabbing" />
</template>

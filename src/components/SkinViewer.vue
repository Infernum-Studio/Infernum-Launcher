<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { IdleAnimation, SkinViewer } from 'skinview3d'
import { useWindowFocus } from '@/focus'
import SkinHead from './SkinHead.vue'

const props = defineProps<{ dataUrl: string; slim: boolean; width?: number; height?: number }>()
const canvas = ref<HTMLCanvasElement | null>(null)
const failed = ref(false)
const focused = useWindowFocus()
let viewer: SkinViewer | null = null
let dragging = false

// Solo se anima si el ratón esta encima
const IDLE_FRAME_MS = 1000 / 20
const reduceMotion = matchMedia('(prefers-reduced-motion: reduce)').matches
let idleTimer: ReturnType<typeof setInterval> | undefined
let drawFrame = 0
let hovered = false

// 4 segundos después de mover la skin, vuelve a su sitio
let home = { theta: 0, phi: 0 }
let away = false
let returnTimer: ReturnType<typeof setTimeout> | undefined
let returnFrame = 0

function requestDraw() {
  if (drawFrame) return
  drawFrame = requestAnimationFrame(() => {
    drawFrame = 0
    viewer?.render()
  })
}

function animate() {
  clearInterval(idleTimer)
  idleTimer = undefined
  if (!hovered || !focused.value || reduceMotion) return
  let last = performance.now()
  idleTimer = setInterval(() => {
    const now = performance.now()
    viewer?.animation?.update(viewer.playerObject, (now - last) / 1000)
    last = now
    requestDraw()
  }, IDLE_FRAME_MS)
}

function setHovered(value: boolean) {
  if (hovered === value) return
  hovered = value
  animate()
}

function onFocusChange(now: boolean) {
  stopReturn()
  if (now) {
    animate()
    if (away) returnTimer = setTimeout(goHome, 4000)
  } else {
    hovered = false
    animate()
  }
}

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
    const t = reduceMotion ? 1 : Math.max(0, Math.min(1, (now - start) / 800))
    const k = t < 0.5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2
    place(from.r, from.theta + dTheta * k, from.phi + dPhi * k)
    requestDraw()
    if (t < 1) returnFrame = requestAnimationFrame(step)
    else away = false
  }
  returnFrame = requestAnimationFrame(step)
}

function stopReturn() {
  clearTimeout(returnTimer)
  cancelAnimationFrame(returnFrame)
}

async function load() {
  await viewer?.loadSkin(props.dataUrl, { model: props.slim ? 'slim' : 'default' })
  requestDraw()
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
      pixelRatio: Math.min(devicePixelRatio, 1.5),
      renderPaused: true,
    })
    if (!reduceMotion) viewer.animation = new IdleAnimation()
    viewer.controls.enableZoom = false
    viewer.controls.enablePan = false
    viewer.camera.position.x = -20
    viewer.camera.lookAt(0, 0, 0)
    home = angles()
    viewer.controls.addEventListener('change', requestDraw)
    viewer.controls.addEventListener('start', () => {
      away = true
      stopReturn()
    })
    viewer.controls.addEventListener('end', () => {
      stopReturn()
      returnTimer = setTimeout(goHome, 4000)
    })
    canvas.value.addEventListener('webglcontextrestored', requestDraw)
    load()
    canvas.value.addEventListener('pointerenter', () => setHovered(true))
    canvas.value.addEventListener('pointerleave', () => setHovered(false))
    canvas.value.addEventListener('pointerdown', () => (dragging = true))
    canvas.value.addEventListener('pointermove', (e) => {
      setHovered(true)
      if (!dragging || e.buttons) return
      dragging = false
      canvas.value?.dispatchEvent(new PointerEvent('pointercancel', { pointerId: e.pointerId }))
    })
    canvas.value.addEventListener('pointerup', () => (dragging = false))
  } catch {
    failed.value = true
  }
})

watch(focused, onFocusChange)
watch(() => [props.dataUrl, props.slim], load)
watch(
  () => [props.width, props.height] as const,
  ([width, height]) => {
    viewer?.setSize(width ?? 260, height ?? 380)
    viewer?.render()
  },
)
onBeforeUnmount(() => {
  clearInterval(idleTimer)
  stopReturn()
  cancelAnimationFrame(drawFrame)
  viewer?.dispose()
  viewer = null
})
</script>

<template>
  <SkinHead v-if="failed" :data-url="dataUrl" :size="128" />
  <canvas v-else ref="canvas" class="cursor-grab active:cursor-grabbing" />
</template>

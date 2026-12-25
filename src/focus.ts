import { readonly, ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'

const focused = ref(document.hasFocus())

// El foco de la ventana, no el del webview
export function useWindowFocus() {
  return readonly(focused)
}

export async function watchWindowFocus() {
  const win = getCurrentWindow()
  await win.onFocusChanged((e) => (focused.value = e.payload))
  focused.value = await win.isFocused()
}

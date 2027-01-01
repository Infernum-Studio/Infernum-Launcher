export function trackKeyboard() {
  const set = (on: boolean) => document.documentElement.classList.toggle('keyboard', on)
  window.addEventListener('pointerdown', () => set(false), true)
  window.addEventListener('keydown', (e) => {
    if (e.key === 'Tab' && !e.altKey && !e.ctrlKey && !e.metaKey) set(true)
  }, true)
}

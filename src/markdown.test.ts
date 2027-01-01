// @vitest-environment jsdom
import { describe, expect, it } from 'vitest'
import { renderMarkdown } from './markdown'

function render(text: string) {
  const div = document.createElement('div')
  div.innerHTML = renderMarkdown(text)
  return div
}

describe('renderMarkdown', () => {
  it('formats text and keeps line breaks', () => {
    const el = render('## Hoy\n**nuevo** jefe\na las 20:00\n\n- uno\n- dos')
    expect(el.querySelector('h2')?.textContent).toBe('Hoy')
    expect(el.querySelector('strong')?.textContent).toBe('nuevo')
    expect(el.querySelectorAll('br')).toHaveLength(1)
    expect(el.querySelectorAll('li')).toHaveLength(2)
  })

  it('links carry the exact URL and cannot navigate', () => {
    const el = render('[Discord](https://discord.gg/x) y https://x.com/a?b=1&c=2')
    const links = [...el.querySelectorAll<HTMLElement>('a')]
    expect(links.map((a) => a.dataset.url)).toEqual(['https://discord.gg/x', 'https://x.com/a?b=1&c=2'])
    expect(links.every((a) => !a.hasAttribute('href') && a.tabIndex === 0)).toBe(true)
  })

  it('links are not rewritten', () => {
    const urls = ['https://es.wikipedia.org/wiki/España', 'https://x.com/a|b', 'https://x.com/a"b', 'https://x.com/a%zz']
    const el = render(urls.map((u) => `[x](${u})`).join(' ') + ' https://x.com/ñ|')
    expect([...el.querySelectorAll<HTMLElement>('a')].map((a) => a.dataset.url)).toEqual([...urls, 'https://x.com/ñ|'])
  })

  it('never outputs HTML, images or unsafe links from the text', () => {
    const el = render(
      '<img src=x onerror=alert(1)><script>alert(1)</script>\n\n![x](https://x.com/a.png)\n\n[a](javascript:alert) [b](http://x.com) [c](https://x.com/"onclick="alert)',
    )
    expect(el.querySelector('img, script, [onerror], [onclick], [href], [src]')).toBeNull()
    expect(el.textContent).toContain('<script>')
    expect([...el.querySelectorAll<HTMLElement>('a')].every((a) => a.dataset.url!.startsWith('https://x.com/'))).toBe(true)
  })
})

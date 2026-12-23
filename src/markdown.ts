import DOMPurify from 'dompurify'
import MarkdownIt from 'markdown-it'

const md = new MarkdownIt({ html: false, linkify: true, breaks: true }).disable('image')
md.linkify.set({ fuzzyLink: false, fuzzyEmail: false })
// El backend lo busca igual en la noticia
md.normalizeLink = (url) => url
md.validateLink = (url) => url.startsWith('https://')

md.renderer.rules.link_open = (tokens, i) => {
  const url = md.utils.escapeHtml(String(tokens[i]?.attrGet('href') ?? ''))
  return `<a role="link" tabindex="0" data-url="${url}" title="${url}">`
}

const ALLOWED = {
  ALLOWED_TAGS: [
    'p', 'br', 'hr', 'strong', 'em', 's', 'a', 'ul', 'ol', 'li', 'blockquote', 'code', 'pre',
    'h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'table', 'thead', 'tbody', 'tr', 'th', 'td',
  ],
  ALLOWED_ATTR: ['role', 'tabindex', 'data-url', 'title', 'start'],
  ALLOW_DATA_ATTR: false,
}

export function renderMarkdown(text: string): string {
  return DOMPurify.sanitize(md.render(text), ALLOWED)
}

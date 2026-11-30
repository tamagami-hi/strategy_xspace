import { Marked, Renderer, TextRenderer, type Tokens } from 'marked'
import styles from '../../styles/docs.module.css'

export interface DocHeading {
  id: string
  text: string
  depth: number
}

export interface RenderedManual {
  id: string
  title: string
  html: string
  headings: readonly DocHeading[]
}

export interface ManualSource {
  id: string
  source: string
}

export type LinkTarget = { kind: 'anchor'; href: string } | { kind: 'away'; href: string } | { kind: 'text' }

const NOT_IN_A_SLUG = /[^\p{L}\p{M}\p{N}\p{Pc} -]/gu
const WEB_ADDRESS = /^https?:\/\//i
const MANUAL_FILE = /^(?:\.\/)?([\w-]+)\.md(?:#(.*))?$/
const DEEPEST_HEADING = 6
const ESCAPES: Record<string, string> = { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }

function escaped(text: string) {
  return text.replace(/[&<>"']/g, (each) => ESCAPES[each])
}

export function slugOf(text: string): string {
  return text.trim().toLowerCase().replace(NOT_IN_A_SLUG, '').replace(/ /g, '-')
}

function anchorOf(manual: string, slug?: string) {
  return slug ? `${manual}-${slug}` : manual
}

export function linkTarget(href: string, manual: string, manuals: readonly string[]): LinkTarget {
  if (WEB_ADDRESS.test(href)) {
    return { kind: 'away', href }
  }
  if (href.startsWith('#')) {
    return { kind: 'anchor', href: `#${anchorOf(manual, href.slice(1))}` }
  }
  const named = MANUAL_FILE.exec(href)
  if (named && manuals.includes(named[1])) {
    return { kind: 'anchor', href: `#${anchorOf(named[1], named[2])}` }
  }
  return { kind: 'text' }
}

function uniqueSlugs() {
  const taken = new Set<string>()
  const repeats = new Map<string, number>()
  return (slug: string) => {
    let count = repeats.get(slug) ?? 0
    let unique = count === 0 ? slug : `${slug}-${count}`
    while (taken.has(unique)) {
      count += 1
      unique = `${slug}-${count}`
    }
    repeats.set(slug, count + 1)
    taken.add(unique)
    return unique
  }
}

function linkHtml(target: LinkTarget, inner: string, title: string | null | undefined) {
  if (target.kind === 'text') {
    return inner
  }
  const titled = title ? ` title="${escaped(title)}"` : ''
  const away = target.kind === 'away' ? ' target="_blank" rel="noreferrer"' : ''
  return `<a href="${escaped(target.href)}"${titled}${away}>${inner}</a>`
}

export function renderManual({ id, source }: ManualSource, manuals: readonly string[]): RenderedManual {
  const headings: DocHeading[] = []
  const unique = uniqueSlugs()
  const plain = new TextRenderer()
  const tables = new Renderer()
  const marked = new Marked({
    gfm: true,
    renderer: {
      heading({ tokens, depth }: Tokens.Heading) {
        const text = this.parser.parseInline(tokens, plain)
        const anchor = depth === 1 ? id : anchorOf(id, unique(slugOf(text)))
        headings.push({ id: anchor, text, depth })
        const level = Math.min(depth + 1, DEEPEST_HEADING)
        return `<h${level} id="${escaped(anchor)}" tabindex="-1">${this.parser.parseInline(tokens)}</h${level}>\n`
      },
      link({ href, title, tokens }: Tokens.Link) {
        return linkHtml(linkTarget(href, id, manuals), this.parser.parseInline(tokens), title)
      },
      table(token: Tokens.Table) {
        return `<div class="${styles.tableWrap}">${tables.table.call(this, token)}</div>\n`
      },
      html({ text }: Tokens.HTML | Tokens.Tag) {
        return escaped(text)
      },
    },
  })
  const html = marked.parse(source, { async: false })
  const title = headings.find((heading) => heading.depth === 1)?.text ?? id
  return { id, title, html, headings }
}

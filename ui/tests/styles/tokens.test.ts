import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs'
import { dirname, join, relative } from 'node:path'
import { describe, expect, it } from 'vitest'

const SOURCE = join(process.cwd(), 'src')
const STYLES = join(SOURCE, 'styles')
const TOKENS = readFileSync(join(STYLES, 'tokens.css'), 'utf8')
const FONTS = readFileSync(join(STYLES, 'fonts.css'), 'utf8')
const AA = 4.5

type Theme = Record<string, string>

function declarations(selector: string) {
  const start = TOKENS.indexOf(selector)
  expect(start, `tokens.css has ${selector}`).toBeGreaterThanOrEqual(0)
  const open = TOKENS.indexOf('{', start + selector.length - 1)
  const close = TOKENS.indexOf('}', open)
  const found: Theme = {}
  for (const [, name, value] of TOKENS.slice(open + 1, close).matchAll(/(--[a-z0-9-]+):\s*([^;]+);/g)) {
    found[name] = value.trim()
  }
  return found
}

const BASE = declarations(':root {')
const DARK = declarations(":root[data-theme='dark'] {")
const SYSTEM_DARK = declarations(":root:not([data-theme='light']) {")
const THEMES: Record<string, Theme> = { light: BASE, dark: { ...BASE, ...DARK } }

function resolve(theme: Theme, name: string): string {
  const value = theme[name]
  expect(value, `${name} is defined`).toBeDefined()
  const named = /^var\((--[a-z0-9-]+)\)$/.exec(value)
  return named ? resolve(theme, named[1]) : value.toLowerCase()
}

function luminance(hex: string) {
  const digits = /^#([0-9a-f]{6})$/.exec(hex)
  expect(digits, `${hex} is a six-digit colour`).not.toBeNull()
  const [r, g, b] = [0, 2, 4].map((at) => {
    const channel = Number.parseInt((digits as RegExpExecArray)[1].slice(at, at + 2), 16) / 255
    return channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4
  })
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}

function contrast(one: string, other: string) {
  const [light, dark] = [luminance(one), luminance(other)].sort((a, b) => b - a)
  return (light + 0.05) / (dark + 0.05)
}

const SECTION_4 = {
  light: {
    '--color-bg': '#f4f6f8',
    '--color-menu': '#ffffff',
    '--color-surface': '#ffffff',
    '--color-border': '#e2e6eb',
    '--color-rule': '#eef1f4',
    '--color-text': '#0f172a',
    '--color-muted': '#5b6474',
    '--color-text-2': '#374151',
    '--color-accent': '#0b6b53',
    '--color-on-accent': '#ffffff',
    '--color-accent-tint': '#e7f4ef',
    '--color-gain': '#0b6b53',
    '--color-loss': '#b42318',
    '--color-warning': '#8a5a00',
    '--color-unknown': '#8a5a00',
  },
  dark: {
    '--color-bg': '#0b0e11',
    '--color-menu': '#0f1318',
    '--color-surface': '#12161b',
    '--color-border': '#222a33',
    '--color-rule': '#1b2129',
    '--color-text': '#e6eaf0',
    '--color-muted': '#9aa4b2',
    '--color-text-2': '#c9d1db',
    '--color-accent': '#f2a93b',
    '--color-on-accent': '#111111',
    '--color-accent-tint': '#2a2216',
    '--color-gain': '#1de38f',
    '--color-loss': '#f83c5c',
    '--color-warning': '#f2a93b',
    '--color-unknown': '#f2a93b',
  },
} as const

const TEXTS = [
  '--color-text',
  '--color-text-2',
  '--color-muted',
  '--color-accent',
  '--color-gain',
  '--color-loss',
  '--color-problem',
  '--color-warning',
  '--color-unknown',
  '--color-call',
  '--color-put',
  '--color-expiry',
]
const CHAIN_TINTS = ['--color-call-tint', '--color-call-itm', '--color-put-tint', '--color-put-itm']
const ON_CHAIN_TINTS = ['--color-text', '--color-muted', '--color-accent', '--color-unknown'].flatMap((text) =>
  CHAIN_TINTS.map((tint) => [text, tint] as const),
)
const SURFACES = ['--color-bg', '--color-menu', '--color-surface', '--color-surface-2']
const ON_TINTS = [
  ['--color-accent', '--color-accent-tint'],
  ['--color-text', '--color-accent-tint'],
  ['--color-gain', '--color-gain-tint'],
  ['--color-loss', '--color-loss-tint'],
  ['--color-problem', '--color-loss-tint'],
  ['--color-warning', '--color-warning-tint'],
  ['--color-warning', '--color-held'],
  ['--color-text', '--color-held'],
  ['--color-on-accent', '--color-accent'],
  ['--color-on-menu-active', '--color-menu-active'],
  ['--color-on-accent', '--color-accent-hover'],
  ['--color-bg', '--color-text'],
  ['--color-call', '--color-call-tint'],
  ['--color-put', '--color-put-tint'],
  ...ON_CHAIN_TINTS,
  ['--color-text', '--color-less-1'],
  ['--color-text', '--color-more-1'],
  ['--color-on-middle', '--color-less-2'],
  ['--color-on-middle', '--color-more-2'],
  ['--color-on-deep', '--color-less-3'],
  ['--color-on-deep', '--color-more-3'],
] as const

describe('UI-2 and UI-3: the two themes of navigation-overhaul.md §4', () => {
  it.each(Object.entries(SECTION_4))('gives the %s theme §4 values under the token names', (theme, values) => {
    for (const [name, value] of Object.entries(values)) {
      expect(resolve(THEMES[theme], name), `${theme} ${name}`).toBe(value)
    }
  })

  it('gives the system dark theme the very values of the chosen dark theme', () => {
    expect(SYSTEM_DARK).toEqual(DARK)
  })

  it('measures contrast as WCAG does', () => {
    expect(contrast('#000000', '#ffffff')).toBeCloseTo(21, 5)
    expect(contrast('#777777', '#ffffff')).toBeCloseTo(4.48, 2)
  })

  it.each(Object.keys(THEMES))('passes 4.5:1 for every text colour on every surface in the %s theme', (theme) => {
    const failing = TEXTS.flatMap((text) =>
      SURFACES.map((surface) => [text, surface, contrast(resolve(THEMES[theme], text), resolve(THEMES[theme], surface))] as const),
    ).filter(([, , ratio]) => ratio < AA)
    expect(failing).toEqual([])
  })

  it.each(Object.keys(THEMES))('colours calls with the gain green and puts with the loss red in the %s theme', (theme) => {
    expect(resolve(THEMES[theme], '--color-call')).toBe(resolve(THEMES[theme], '--color-gain'))
    expect(resolve(THEMES[theme], '--color-put')).toBe(resolve(THEMES[theme], '--color-loss'))
    expect(resolve(THEMES[theme], '--color-call-tint')).toBe(resolve(THEMES[theme], '--color-surface'))
    expect(resolve(THEMES[theme], '--color-put-tint')).toBe(resolve(THEMES[theme], '--color-surface'))
  })

  it.each(Object.keys(THEMES))('passes 4.5:1 for text on its tints and on the accent in the %s theme', (theme) => {
    const failing = ON_TINTS.map(
      ([text, surface]) => [text, surface, contrast(resolve(THEMES[theme], text), resolve(THEMES[theme], surface))] as const,
    ).filter(([, , ratio]) => ratio < AA)
    expect(failing).toEqual([])
  })
})

function files(folder: string, pattern: RegExp): string[] {
  return readdirSync(folder).flatMap((name) => {
    const path = join(folder, name)
    return statSync(path).isDirectory() ? files(path, pattern) : pattern.test(name) ? [path] : []
  })
}

describe('UI-2: the fonts, self-hosted', () => {
  it('names Inter for text, Space Grotesk for titles and IBM Plex Mono for figures', () => {
    expect(BASE['--font-body']).toMatch(/^'Inter',/)
    expect(BASE['--font-display']).toMatch(/^'Space Grotesk',/)
    expect(BASE['--font-mono']).toMatch(/^'IBM Plex Mono',/)
  })

  it('declares each face from a file bundled with the app, latin and latin-ext', () => {
    const faces = [...FONTS.matchAll(/font-family: '([^']+)';[^}]*?src: url\('([^']+)'\)/g)].map(([, family, path]) => {
      expect(existsSync(join(STYLES, path)), path).toBe(true)
      return `${family} ${path.includes('latin-ext') ? 'latin-ext' : 'latin'}`
    })
    expect(new Set(faces)).toEqual(
      new Set(['Inter', 'Space Grotesk', 'IBM Plex Mono'].flatMap((family) => [`${family} latin`, `${family} latin-ext`])),
    )
    expect(FONTS).not.toMatch(/https?:/)
  })

  it('keeps no Geist anywhere in the app', () => {
    const named = files(SOURCE, /\.(ts|tsx|css|html|woff2)$/).filter(
      (path) => /geist/i.test(path) || (!path.endsWith('.woff2') && /geist/i.test(readFileSync(path, 'utf8'))),
    )
    expect(named.map((path) => relative(SOURCE, path))).toEqual([])
    expect(readFileSync(join(dirname(SOURCE), 'index.html'), 'utf8')).not.toMatch(/geist/i)
  })
})

describe('the token names are the contract', () => {
  it('defines every custom property the app reads', () => {
    const defined = new Set([
      ...Object.keys(BASE),
      ...files(SOURCE, /\.css$/).flatMap((path) =>
        [...readFileSync(path, 'utf8').matchAll(/(--[a-z0-9-]+):/g)].map(([, name]) => name),
      ),
    ])
    const read = files(SOURCE, /\.(ts|tsx|css)$/).flatMap((path) =>
      [...readFileSync(path, 'utf8').matchAll(/var\((--[a-z0-9-]+)|'(--[a-z0-9-]+)'/g)].map(
        ([, inCss, inCode]) => `${relative(SOURCE, path)} ${inCss ?? inCode}`,
      ),
    )
    expect(read.filter((each) => !defined.has(each.split(' ')[1]))).toEqual([])
  })

  it('redefines in the dark theme only names the light theme has', () => {
    expect(Object.keys(DARK).filter((name) => !(name in BASE))).toEqual([])
  })
})

import { readFileSync } from 'node:fs'
import { join } from 'node:path'

export const PALETTE_CSS = readFileSync(join(process.cwd(), 'src/charts/palette.css'), 'utf8')

const STUDIO = {
  '--color-text': '#0f172a',
  '--color-text-2': '#374151',
  '--color-muted': '#5b6474',
  '--color-border': '#e2e6eb',
  '--color-border-strong': '#cbd2da',
  '--color-surface': '#ffffff',
  '--color-accent': '#0b6b53',
  '--color-gain': '#0b6b53',
  '--color-loss': '#b42318',
  '--color-loss-tint': '#fdeceb',
  '--font-body': '"Inter",sans-serif',
  '--font-mono': '"IBM Plex Mono",monospace',
}

const TERMINAL = {
  ...STUDIO,
  '--color-text': '#e6eaf0',
  '--color-text-2': '#c9d1db',
  '--color-muted': '#9aa4b2',
  '--color-border': '#222a33',
  '--color-border-strong': '#2e3742',
  '--color-surface': '#12161b',
  '--color-accent': '#f2a93b',
  '--color-gain': '#1de38f',
  '--color-loss': '#f83c5c',
  '--color-loss-tint': '#2d1715',
}

export const TOKEN_VALUES = { light: STUDIO, dark: TERMINAL }

function block(selector: string, values: Record<string, string>) {
  return `${selector} {\n${Object.entries(values)
    .map(([name, value]) => `  ${name}: ${value};`)
    .join('\n')}\n}\n`
}

export function themeSheet() {
  const style = document.createElement('style')
  style.textContent = block(':root', STUDIO) + block(":root[data-theme='dark']", TERMINAL) + PALETTE_CSS
  document.head.append(style)
  return () => style.remove()
}

export function chartColour(name: string, theme: 'light' | 'dark') {
  const selector = theme === 'light' ? ':root {' : ":root[data-theme='dark'] {"
  const body = PALETTE_CSS.slice(PALETTE_CSS.indexOf(selector))
  const found = new RegExp(`${name}:\\s*([^;]+);`).exec(body)
  if (!found) {
    throw new Error(`palette.css has no ${name} for ${theme}`)
  }
  return found[1].trim()
}

export function chooseTheme(theme: 'light' | 'dark' | null) {
  if (theme === null) {
    delete document.documentElement.dataset.theme
  } else {
    document.documentElement.dataset.theme = theme
  }
}

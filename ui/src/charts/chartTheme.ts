import './palette.css'
import { useSyncExternalStore } from 'react'

const SYSTEM_DARK = '(prefers-color-scheme: dark)'
const SERIES_SLOTS = 8
const SCALE_STEPS = 7
const CLOSEST_SLOTS = 10

export interface ChartTheme {
  text: string
  soft: string
  muted: string
  grid: string
  axis: string
  surface: string
  accent: string
  gain: string
  loss: string
  lossTint: string
  series: readonly string[]
  sequential: readonly string[]
  diverging: readonly string[]
  closest: readonly string[]
  body: string
  mono: string
}

function read(name: string) {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim()
}

function steps(name: string, count: number) {
  return Array.from({ length: count }, (_, at) => read(`--chart-${name}-${at + 1}`))
}

export function readChartTheme(): ChartTheme {
  return {
    text: read('--color-text'),
    soft: read('--color-text-2'),
    muted: read('--color-muted'),
    grid: read('--color-border'),
    axis: read('--color-border-strong'),
    surface: read('--color-surface'),
    accent: read('--color-accent'),
    gain: read('--chart-gain'),
    loss: read('--chart-loss'),
    lossTint: read('--color-loss-tint'),
    series: steps('series', SERIES_SLOTS),
    sequential: steps('sequential', SCALE_STEPS),
    diverging: steps('diverging', SCALE_STEPS),
    closest: steps('closest', CLOSEST_SLOTS),
    body: read('--font-body'),
    mono: read('--font-mono'),
  }
}

let current: ChartTheme | null = null
let stopWatching: (() => void) | null = null
const listeners = new Set<() => void>()

function sameTheme(first: ChartTheme, second: ChartTheme) {
  return JSON.stringify(first) === JSON.stringify(second)
}

function refreshed() {
  const next = readChartTheme()
  if (current === null || !sameTheme(current, next)) {
    current = next
  }
  return current
}

function changed() {
  const before = current
  if (refreshed() !== before) {
    listeners.forEach((listener) => listener())
  }
}

function watch() {
  const observer = new MutationObserver(changed)
  observer.observe(document.documentElement, { attributes: true })
  const system = typeof window.matchMedia === 'function' ? window.matchMedia(SYSTEM_DARK) : null
  system?.addEventListener('change', changed)
  return () => {
    observer.disconnect()
    system?.removeEventListener('change', changed)
  }
}

function subscribe(listener: () => void) {
  listeners.add(listener)
  if (stopWatching === null) {
    stopWatching = watch()
    changed()
  }
  return () => {
    listeners.delete(listener)
    if (listeners.size === 0) {
      stopWatching?.()
      stopWatching = null
    }
  }
}

export function chartTheme(): ChartTheme {
  return stopWatching === null || current === null ? refreshed() : current
}

export function useChartTheme(): ChartTheme {
  return useSyncExternalStore(subscribe, chartTheme)
}

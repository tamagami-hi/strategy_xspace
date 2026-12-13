import { type IndicatorKey, isIndicator, isLadderFactor } from './indicatorLines'

export const WIDTHS = [
  [1, '1s'],
  [5, '5s'],
  [15, '15s'],
  [60, '1m'],
  [180, '3m'],
  [300, '5m'],
  [900, '15m'],
] as const

export type Width = (typeof WIDTHS)[number][0]
export type Style = 'candles' | 'line'

export const LAYOUTS = [
  ['one', 'One chart', 1],
  ['columns', 'Two charts side by side', 2],
  ['rows', 'Two charts, one above the other', 2],
  ['three', 'One large chart and two small', 3],
  ['four', 'Four charts', 4],
] as const

export type LayoutName = (typeof LAYOUTS)[number][0]

export interface Layers {
  boxes: boolean
  levels: boolean
}

export const ALL_LAYERS: Layers = { boxes: true, levels: true }

export interface PaneLook {
  width: Width
  style: Style
  fit?: boolean
  indicators?: IndicatorKey[]
  layers?: Layers
  strategyLines?: string[]
  ladderFactor?: number
}

export interface Remembered {
  layout: LayoutName
  looks: PaneLook[]
}

export const MOST_PANES = 4
const KEY = 'strategyspace.replay.charts'
const FIRST_LOOK: PaneLook = { width: 60, style: 'candles' }
const FIRST: Remembered = { layout: 'one', looks: [] }

export function panesOf(layout: LayoutName) {
  return LAYOUTS.find(([name]) => name === layout)?.[2] ?? 1
}

export function lookAt(looks: readonly PaneLook[], at: number): PaneLook {
  return looks.at(at) ?? FIRST_LOOK
}

function isListOf(value: unknown, each: (item: unknown) => boolean) {
  return value === undefined || (Array.isArray(value) && value.every(each))
}

function isLook(value: unknown): value is PaneLook {
  const look = value as Partial<PaneLook> | null
  const fit = look?.fit === undefined || typeof look.fit === 'boolean'
  const layers = look?.layers === undefined || (typeof look.layers === 'object' && look.layers !== null)
  const lists = isListOf(look?.indicators, isIndicator) && isListOf(look?.strategyLines, (id) => typeof id === 'string')
  const factor = look?.ladderFactor === undefined || isLadderFactor(look.ladderFactor)
  return WIDTHS.some(([width]) => width === look?.width) && (look?.style === 'candles' || look?.style === 'line') && fit && layers && lists && factor
}

function keptLook(look: PaneLook): PaneLook {
  const { layers, ...rest } = look
  return layers === undefined ? rest : { ...rest, layers: { boxes: layers.boxes !== false, levels: layers.levels !== false } }
}

export function remembered(): Remembered {
  try {
    const kept = JSON.parse(localStorage.getItem(KEY) ?? 'null') as Partial<Remembered> | null
    const layout = LAYOUTS.find(([name]) => name === kept?.layout)?.[0] ?? FIRST.layout
    const looks = Array.isArray(kept?.looks) ? kept.looks.slice(0, MOST_PANES).map((look) => (isLook(look) ? keptLook(look) : FIRST_LOOK)) : FIRST.looks
    return { layout, looks }
  } catch {
    return FIRST
  }
}

export function remember(kept: Remembered) {
  try {
    localStorage.setItem(KEY, JSON.stringify(kept))
  } catch {
    return
  }
}

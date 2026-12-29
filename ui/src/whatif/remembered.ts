import { LAYOUTS, type LayoutName, type Style, WIDTHS, type Width, panesOf } from '../replay/charts/layouts'
import { type WhatIfAddress, readAddress } from './address'
import { type Content, FIRST_CONTENTS, readContent } from './contents'
import { FIRST_SHARE, readShare } from './share'
import { FIRST_SWITCHES, type Switches } from './switches'

export interface ChartLook {
  width: Width
  style: Style
}

export interface ListedChart {
  id: string
  content: Content
  look: ChartLook
}

export interface RememberedView {
  layout: LayoutName
  share: number
  charts: readonly ListedChart[]
}

const KEY = 'strategyspace.whatif'
const FIRST_LOOK: ChartLook = { width: 60, style: 'candles' }
const FIRST_LAYOUT: LayoutName = 'rows'
const ONE_LARGE_TWO_SMALL = 3
const ONLY_THIS_VISIT: readonly string[] = ['realDay', 'outline', 'trace'] satisfies (keyof Switches)[]

export const BIG_LAYOUTS = LAYOUTS.filter(([name]) => panesOf(name) !== ONE_LARGE_TWO_SMALL)

type Stored = Partial<Record<'layout' | 'bigShare' | 'charts' | 'switches' | 'last', unknown>>

let made = 0

export function listed(content: Content, look: ChartLook = FIRST_LOOK): ListedChart {
  made += 1
  return { id: `chart ${made}`, content, look }
}

export function isSpot({ content }: Pick<ListedChart, 'content'>) {
  return content.kind === 'spot'
}

function stored(): Stored {
  try {
    const found: unknown = JSON.parse(localStorage.getItem(KEY) ?? 'null')
    return typeof found === 'object' && found !== null ? found : {}
  } catch {
    return {}
  }
}

function store(change: Stored) {
  try {
    localStorage.setItem(KEY, JSON.stringify({ ...stored(), ...change }))
  } catch {
    return
  }
}

function readLook(value: unknown): ChartLook {
  const { width, style } = (value ?? {}) as Partial<ChartLook>
  const known = WIDTHS.find(([each]) => each === width)?.[0]
  return known !== undefined && (style === 'candles' || style === 'line') ? { width: known, style } : FIRST_LOOK
}

function readChart(value: unknown): ListedChart[] {
  const content = readContent(value)
  return content === null ? [] : [listed(content, readLook((value as { look?: unknown }).look))]
}

function withOneSpot(charts: readonly ListedChart[]) {
  const first = charts.findIndex(isSpot)
  return first < 0 ? [listed({ kind: 'spot' }), ...charts] : charts.filter((chart, at) => at === first || !isSpot(chart))
}

function readCharts(value: unknown) {
  return Array.isArray(value) ? withOneSpot(value.flatMap(readChart)) : FIRST_CONTENTS.map((content) => listed(content))
}

export function rememberedView(): RememberedView {
  const { layout, bigShare, charts } = stored()
  return {
    layout: BIG_LAYOUTS.find(([name]) => name === layout)?.[0] ?? FIRST_LAYOUT,
    share: readShare(bigShare) ?? FIRST_SHARE,
    charts: readCharts(charts),
  }
}

export function rememberView({ layout, share, charts }: RememberedView) {
  store({ layout, bigShare: share, charts: charts.map(({ content, look }) => ({ ...content, look })) })
}

export function rememberedSwitches(): Switches {
  const held = (stored().switches ?? {}) as Partial<Record<string, unknown>>
  const isKept = (name: string) => !ONLY_THIS_VISIT.includes(name) && typeof held[name] === 'boolean'
  return Object.fromEntries(Object.entries(FIRST_SWITCHES).map(([name, first]) => [name, isKept(name) ? held[name] : first])) as unknown as Switches
}

export function rememberSwitches(switches: Switches) {
  store({ switches })
}

export function rememberedStart(): WhatIfAddress | null {
  const { last } = stored()
  return typeof last === 'object' && last !== null ? readAddress(last as Record<string, unknown>) : null
}

export function rememberStart(last: WhatIfAddress) {
  store({ last })
}

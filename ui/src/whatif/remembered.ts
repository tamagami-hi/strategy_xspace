import { type Style, WIDTHS, type Width } from '../replay/charts/layouts'
import { type Content, FIRST_CONTENTS, readContent } from './contents'

export interface ChartLook {
  width: Width
  style: Style
}

export interface ListedChart {
  id: string
  content: Content
  look: ChartLook
}

const KEY = 'strategyspace.whatif'
const FIRST_LOOK: ChartLook = { width: 60, style: 'candles' }

let made = 0

export function listed(content: Content, look: ChartLook = FIRST_LOOK): ListedChart {
  made += 1
  return { id: `chart ${made}`, content, look }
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

function readCharts(): unknown {
  try {
    return (JSON.parse(localStorage.getItem(KEY) ?? 'null') as { charts?: unknown } | null)?.charts
  } catch {
    return undefined
  }
}

export function rememberedCharts(): ListedChart[] {
  const charts = readCharts()
  return Array.isArray(charts) ? charts.flatMap(readChart) : FIRST_CONTENTS.map((content) => listed(content))
}

export function rememberCharts(charts: readonly ListedChart[]) {
  try {
    localStorage.setItem(KEY, JSON.stringify({ charts: charts.map(({ content, look }) => ({ ...content, look })) }))
  } catch {
    return
  }
}

import type { ChartTheme } from './chartTheme'
import { compactMargin, plotlyScale, rootFontPixels } from './figures'

type Plain = Record<string, unknown>

const TRANSPARENT = 'rgba(0,0,0,0)'
const TICK_REM = 0.75
const LABEL_REM = 0.8125
const HAIRLINE_REM = 0.0625
const LINE_REM = 0.125
const MARKER_REM = 0.5
const COLORBAR_REM = 0.75
const BAR_END_REM = 0.125
const MOST_ROUNDED_BARS = 20
const HEX = /^#[0-9a-f]{6}$/i
const RGBA = /^rgba\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*,\s*([\d.]+)\s*\)$/i
const COLOUR_KEYS = new Set(['color', 'fillcolor'])
const LEVEL_LEGEND = { orientation: 'h', x: 0, xanchor: 'left', y: 1, yanchor: 'bottom' }

const WORKER_COLOURS: Record<string, (theme: ChartTheme) => string> = {
  '#1f77b4': (theme) => theme.series[0],
  '#d62728': (theme) => theme.series[7],
  '#7f7f7f': (theme) => theme.muted,
  '#000000': (theme) => theme.text,
}

const WORKER_DIVERGING = [
  'rgb(103,0,31)',
  'rgb(178,24,43)',
  'rgb(214,96,77)',
  'rgb(244,165,130)',
  'rgb(253,219,199)',
  'rgb(247,247,247)',
  'rgb(209,229,240)',
  'rgb(146,197,222)',
  'rgb(67,147,195)',
  'rgb(33,102,172)',
  'rgb(5,48,97)',
]

function isPlain(value: unknown): value is Plain {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function isWorkerDiverging(value: unknown) {
  return (
    Array.isArray(value) &&
    value.length === WORKER_DIVERGING.length &&
    value.every((stop, at) => Array.isArray(stop) && stop[1] === WORKER_DIVERGING[at])
  )
}

function hexOf(channels: string[]) {
  return `#${channels.map((channel) => Number(channel).toString(16).padStart(2, '0')).join('')}`
}

function rgbaOf(hex: string, alpha: string) {
  if (!HEX.test(hex)) {
    return null
  }
  const [red, green, blue] = [1, 3, 5].map((at) => Number.parseInt(hex.slice(at, at + 2), 16))
  return `rgba(${red}, ${green}, ${blue}, ${alpha})`
}

function recoloured(colour: string, theme: ChartTheme) {
  const plain = WORKER_COLOURS[colour.toLowerCase()]
  if (plain) {
    return plain(theme)
  }
  const found = RGBA.exec(colour)
  const mapped = found && WORKER_COLOURS[hexOf(found.slice(1, 4))]
  return (found && mapped && rgbaOf(mapped(theme), found[4])) || colour
}

function themedValue(key: string, value: unknown, theme: ChartTheme): unknown {
  if (typeof value === 'string' && COLOUR_KEYS.has(key)) {
    return recoloured(value, theme)
  }
  if (key === 'colorscale' && isWorkerDiverging(value)) {
    return plotlyScale(theme.diverging)
  }
  if (isPlain(value)) {
    return themedObject(value, theme)
  }
  return Array.isArray(value) && isPlain(value[0]) ? themedList(value, theme) : value
}

function themedObject(object: Plain, theme: ChartTheme): Plain {
  const entries = Object.entries(object).map(([key, value]) => [key, themedValue(key, value, theme)] as const)
  return entries.some(([key, value]) => value !== object[key]) ? Object.fromEntries(entries) : object
}

function themedList(list: unknown[], theme: ChartTheme): unknown[] {
  const themed = list.map((item) => (isPlain(item) ? themedObject(item, theme) : item))
  return themed.some((item, at) => item !== list[at]) ? themed : list
}

function sizes() {
  const rem = rootFontPixels()
  return (rems: number) => rems * rem
}

function axisOf(theme: ChartTheme, size: (rems: number) => number) {
  const hairline = size(HAIRLINE_REM)
  return {
    automargin: true,
    gridcolor: theme.grid,
    gridwidth: hairline,
    zerolinecolor: theme.axis,
    zerolinewidth: hairline,
    linecolor: theme.axis,
    tickcolor: theme.axis,
    tickfont: { family: theme.mono, color: theme.muted, size: size(TICK_REM) },
    title: { font: { family: theme.body, color: theme.soft, size: size(LABEL_REM) } },
    spikecolor: theme.muted,
    spikethickness: hairline,
    spikedash: 'solid',
    spikemode: 'across',
  }
}

function layoutTemplate(theme: ChartTheme, size: (rems: number) => number) {
  const axis = axisOf(theme, size)
  const label = { family: theme.body, color: theme.soft, size: size(LABEL_REM) }
  return {
    paper_bgcolor: TRANSPARENT,
    plot_bgcolor: TRANSPARENT,
    font: label,
    colorway: theme.series,
    colorscale: {
      sequential: plotlyScale(theme.sequential),
      sequentialminus: plotlyScale(theme.sequential),
      diverging: plotlyScale(theme.diverging),
    },
    xaxis: { ...axis, showgrid: false },
    yaxis: axis,
    legend: { font: label, bgcolor: TRANSPARENT },
    hoverlabel: {
      bgcolor: theme.surface,
      bordercolor: theme.axis,
      font: { family: theme.mono, color: theme.text, size: size(TICK_REM) },
      align: 'left',
    },
    annotationdefaults: { font: { family: theme.body, color: theme.muted, size: size(TICK_REM) } },
    shapedefaults: { line: { color: theme.muted, width: size(HAIRLINE_REM) } },
    barcornerradius: size(BAR_END_REM),
  }
}

function dataTemplate(theme: ChartTheme, size: (rems: number) => number) {
  const gapped = { marker: { line: { color: theme.surface, width: size(HAIRLINE_REM) } } }
  const ranged = { ...gapped, error_y: { color: theme.text } }
  const colorbar = {
    outlinewidth: 0,
    thickness: size(COLORBAR_REM),
    tickfont: { family: theme.mono, color: theme.muted, size: size(TICK_REM) },
    title: { font: { family: theme.body, color: theme.soft, size: size(LABEL_REM) } },
  }
  return {
    bar: [ranged],
    histogram: [gapped],
    waterfall: [
      {
        increasing: { marker: { color: theme.gain } },
        decreasing: { marker: { color: theme.loss } },
        totals: { marker: { color: theme.series[0] } },
        connector: { line: { color: theme.axis, width: size(HAIRLINE_REM) } },
      },
    ],
    scatter: [{ line: { width: size(LINE_REM) }, marker: { size: size(MARKER_REM) } }],
    heatmap: [{ colorscale: plotlyScale(theme.sequential), colorbar }],
  }
}

function isDense(trace: unknown): trace is Plain {
  if (!isPlain(trace)) {
    return false
  }
  const points = [trace.x, trace.y].find(Array.isArray)
  return trace.type === 'histogram' || (trace.type === 'bar' && points !== undefined && points.length > MOST_ROUNDED_BARS)
}

function squared(trace: Plain) {
  return { ...trace, marker: { cornerradius: 0, ...(isPlain(trace.marker) ? trace.marker : {}) } }
}

export function themedData(data: unknown[], theme: ChartTheme): unknown[] {
  const themed = themedList(data, theme)
  return themed.some(isDense) ? themed.map((trace) => (isDense(trace) ? squared(trace) : trace)) : themed
}

function isUnderThePlot(mark: unknown): mark is Plain & { text: string } {
  return isPlain(mark) && typeof mark.text === 'string' && mark.yref === 'paper' && typeof mark.y === 'number' && mark.y < 0
}

function marksOf({ annotations }: Plain): unknown[] {
  return Array.isArray(annotations) ? annotations : []
}

export function figureNote(layout: object | undefined): string | null {
  const drawn = { ...layout } as Plain
  const { title } = drawn
  const subtitle = isPlain(title) && isPlain(title.subtitle) ? title.subtitle.text : null
  return typeof subtitle === 'string' ? subtitle : (marksOf(drawn).find(isUnderThePlot)?.text ?? null)
}

function withoutNote(layout: Plain): Plain {
  const marks = marksOf(layout)
  if (!marks.some(isUnderThePlot)) {
    return layout
  }
  const { b: _, ...margin } = isPlain(layout.margin) ? layout.margin : {}
  return { ...layout, margin, annotations: marks.filter((mark) => !isUnderThePlot(mark)) }
}

function marginOf(margin: unknown, titled: boolean) {
  const room = compactMargin()
  const own = isPlain(margin) ? margin : {}
  return { ...room, ...own, ...(titled ? { t: room.t } : {}) }
}

export function themedLayout(layout: object | undefined, theme: ChartTheme): object {
  const size = sizes()
  const { title, margin, legend, ...own } = themedObject(withoutNote({ ...layout }), theme)
  return {
    ...own,
    margin: marginOf(margin, title !== undefined),
    legend: { ...(isPlain(legend) ? legend : {}), ...LEVEL_LEGEND },
    template: { layout: layoutTemplate(theme, size), data: dataTemplate(theme, size) },
    autosize: true,
  }
}

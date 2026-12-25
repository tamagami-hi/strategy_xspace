import { afterEach, describe, expect, it } from 'vitest'
import { compactMargin } from '../../src/charts/figures'
import { figureNote, themedData, themedLayout } from '../../src/charts/plotlyTheme'
import { OTHER_THEME, THEME } from './themes'

interface Axis {
  tickfont: { family: string; color: string; size: number }
  title: { font: { family: string; color: string } }
  gridcolor: string
  zerolinecolor: string
  automargin: boolean
}

interface Template {
  layout: {
    colorway: string[]
    font: { family: string; color: string }
    xaxis: Axis
    yaxis: Axis
    hoverlabel: { bgcolor: string; bordercolor: string; font: { family: string; color: string } }
    legend: { font: { family: string } }
    colorscale: { sequential: [number, string][]; diverging: [number, string][] }
    paper_bgcolor: string
    plot_bgcolor: string
  }
  data: {
    waterfall: { increasing: { marker: { color: string } }; decreasing: { marker: { color: string } } }[]
    heatmap: { colorscale: [number, string][] }[]
    bar: { marker: { line: { color: string } }; error_y: { color: string } }[]
  }
}

function templateOf(layout: object) {
  return (layout as { template: Template }).template
}

function scaleOf(colours: readonly string[]) {
  return colours.map((colour, at) => [at / (colours.length - 1), colour])
}

const WORKER_LAYOUT = {
  template: {},
  title: { text: 'Daily net P&L' },
  xaxis: { title: { text: 'week of' } },
  yaxis: { title: { text: 'weekday' } },
  annotations: [{ text: 'observed', x: 1, y: 1 }],
  shapes: [
    { type: 'line', x0: 1, x1: 1, line: { color: '#d62728', width: 2 } },
    { type: 'line', x0: 2, x1: 2, line: { color: '#7f7f7f', dash: 'dot' } },
    { type: 'rect', x0: 3, x1: 4, fillcolor: 'rgba(214, 39, 40, 0.15)', line: { width: 0 } },
  ],
}

describe('the ends of the bars', () => {
  const bars = (count: number, marker?: object) => ({ type: 'bar', x: Array.from({ length: count }, (_, at) => at), y: [1], ...(marker && { marker }) })

  it('are square on a dense chart, whose short bars a rounded end would drop', () => {
    const [few, many, histogram, line] = themedData([bars(20), bars(21, { color: '#123456' }), { type: 'histogram', x: [1] }, { type: 'scatter', x: [1] }], THEME)
    expect(few).not.toHaveProperty('marker.cornerradius')
    expect(many).toMatchObject({ marker: { cornerradius: 0 } })
    expect(many).toHaveProperty('marker.color')
    expect(histogram).toMatchObject({ marker: { cornerradius: 0 } })
    expect(line).not.toHaveProperty('marker')
  })
})

describe("a theme template laid over a worker's figure", () => {
  afterEach(() => {
    document.documentElement.style.fontSize = ''
  })

  it("styles the figure in the theme's palette and fonts, and keeps its axes' titles and words", () => {
    document.documentElement.style.fontSize = '16px'
    const layout = themedLayout(WORKER_LAYOUT, THEME)
    const { layout: template, data } = templateOf(layout)
    expect(template.colorway).toEqual(THEME.series)
    expect(template.font).toMatchObject({ family: THEME.body, color: THEME.soft })
    for (const axis of [template.xaxis, template.yaxis]) {
      expect(axis.tickfont).toMatchObject({ family: THEME.mono, color: THEME.muted })
      expect(axis.title.font).toMatchObject({ family: THEME.body, color: THEME.soft })
      expect(axis).toMatchObject({ gridcolor: THEME.grid, zerolinecolor: THEME.axis })
    }
    expect(template.hoverlabel).toMatchObject({ bgcolor: THEME.surface, bordercolor: THEME.axis })
    expect(template.hoverlabel.font).toMatchObject({ family: THEME.mono, color: THEME.text })
    expect(template.legend.font.family).toBe(THEME.body)
    expect(template.colorscale.sequential).toEqual(scaleOf(THEME.sequential))
    expect(template.colorscale.diverging).toEqual(scaleOf(THEME.diverging))
    expect(template.paper_bgcolor).toBe('rgba(0,0,0,0)')
    expect(template.plot_bgcolor).toBe('rgba(0,0,0,0)')
    expect(data.waterfall[0].increasing.marker.color).toBe(THEME.gain)
    expect(data.waterfall[0].decreasing.marker.color).toBe(THEME.loss)
    expect(data.heatmap[0].colorscale).toEqual(scaleOf(THEME.sequential))
    expect(data.bar[0].marker.line.color).toBe(THEME.surface)
    expect(layout).toMatchObject({
      xaxis: WORKER_LAYOUT.xaxis,
      yaxis: WORKER_LAYOUT.yaxis,
      annotations: WORKER_LAYOUT.annotations,
      autosize: true,
    })
  })

  it('draws the range on a bar in the colour of the text, light on dark and dark on light', () => {
    for (const theme of [THEME, OTHER_THEME]) {
      expect(templateOf(themedLayout(WORKER_LAYOUT, theme)).data.bar[0].error_y.color).toBe(theme.text)
    }
  })

  it('drops the title its card already gives, with the room kept for it, and leaves the rest of its margins', () => {
    document.documentElement.style.fontSize = '1rem'
    const drawn = (layout: object) => themedLayout(layout, THEME) as { title?: object; margin: Record<string, number> }
    expect(drawn(WORKER_LAYOUT).title).toBeUndefined()
    expect(drawn(WORKER_LAYOUT).margin).toEqual(compactMargin())
    expect(drawn({ ...WORKER_LAYOUT, margin: { t: 130, b: 110 } }).margin).toEqual({ ...compactMargin(), b: 110 })
    expect(drawn({ margin: compactMargin(3) }).margin).toEqual(compactMargin(3))
  })

  it('lays every legend level above its plot, which takes the width of its card', () => {
    const level = { orientation: 'h', x: 0, xanchor: 'left', y: 1, yanchor: 'bottom' }
    expect(themedLayout(WORKER_LAYOUT, THEME)).toMatchObject({ legend: level })
    expect(themedLayout({ legend: { x: 1.02, title: { text: 'days' } } }, THEME)).toMatchObject({
      legend: { ...level, title: { text: 'days' } },
    })
    const { xaxis, yaxis } = templateOf(themedLayout(WORKER_LAYOUT, THEME)).layout
    expect([xaxis.automargin, yaxis.automargin]).toEqual([true, true])
  })

  it("recolours the worker's own marks into the theme and leaves the original figure as it was", () => {
    const before = structuredClone(WORKER_LAYOUT)
    const { shapes } = themedLayout(WORKER_LAYOUT, THEME) as typeof WORKER_LAYOUT
    expect(shapes.map((shape) => shape.line)).toEqual([
      { color: THEME.series[7], width: 2 },
      { color: THEME.muted, dash: 'dot' },
      { width: 0 },
    ])
    expect(shapes[2].fillcolor).toBe('rgba(160, 0, 8, 0.15)')
    expect(WORKER_LAYOUT).toEqual(before)
  })

  it('says a note drawn under a plot beside it instead, and gives the plot back its room', () => {
    const under = { text: 'Not explained is what is left.', xref: 'paper', yref: 'paper', x: 0, y: -0.28, showarrow: false }
    const mark = { text: 'this run', x: 1, yref: 'paper', y: 1, showarrow: false }
    const stored = { annotations: [under, mark], margin: { b: 110 } }
    expect(figureNote(stored)).toBe('Not explained is what is left.')
    expect(themedLayout(stored, THEME)).toMatchObject({ annotations: [mark], margin: compactMargin() })
    expect(figureNote({ annotations: [mark] })).toBeNull()
    expect(figureNote({ ...stored, title: { text: 'PBO', subtitle: { text: 'unpurged' } } })).toBe('unpurged')
  })

  it('reads the sizes from the root font size when it draws', () => {
    document.documentElement.style.fontSize = '20px'
    const large = templateOf(themedLayout({}, THEME)).layout.xaxis.tickfont.size
    document.documentElement.style.fontSize = '10px'
    const small = templateOf(themedLayout({}, THEME)).layout.xaxis.tickfont.size
    expect(large).toBe(2 * small)
  })
})

const WORKER_RDBU = [
  [0.0, 'rgb(103,0,31)'],
  [0.1, 'rgb(178,24,43)'],
  [0.2, 'rgb(214,96,77)'],
  [0.3, 'rgb(244,165,130)'],
  [0.4, 'rgb(253,219,199)'],
  [0.5, 'rgb(247,247,247)'],
  [0.6, 'rgb(209,229,240)'],
  [0.7, 'rgb(146,197,222)'],
  [0.8, 'rgb(67,147,195)'],
  [0.9, 'rgb(33,102,172)'],
  [1.0, 'rgb(5,48,97)'],
]

describe("a worker figure's traces in the theme", () => {
  const x = [1, 2, 3]
  const z = [
    [1, -1],
    [0, 2],
  ]

  it('keeps every value, name and text, recolouring only the colours the worker wrote', () => {
    const data = [
      { type: 'bar', x, y: x, name: 'resamples' },
      { type: 'scatter', x, y: x, name: 'median', line: { color: '#1f77b4', width: 2 } },
      { type: 'scatter', x, y: x, fillcolor: 'rgba(31, 119, 180, 0.3)', line: { width: 0 } },
      { type: 'scatter', x, y: x, name: 'net P&L', mode: 'markers', marker: { color: '#000000' } },
      { type: 'heatmap', x, y: x, z, text: z, colorscale: WORKER_RDBU, zmid: 0, colorbar: { title: { text: '₹' } } },
      { type: 'heatmap', x, y: x, z, colorscale: [[0, '#000000'], [1, '#ffffff']] },
      { type: 'bar', x, y: x, marker: { color: '#123456' } },
    ]
    const before = structuredClone(data)
    const themed = themedData(data, THEME) as typeof data
    expect(themed[0]).toBe(data[0])
    expect(themed[1]).toEqual({ ...data[1], line: { color: THEME.series[0], width: 2 } })
    expect(themed[2].fillcolor).toMatch(/^rgba\(\d+, \d+, \d+, 0\.3\)$/)
    expect(themed[2].fillcolor).not.toBe(data[2].fillcolor)
    expect(themed[3]).toEqual({ ...data[3], marker: { color: THEME.text } })
    expect(themed[4]).toEqual({ ...data[4], colorscale: scaleOf(THEME.diverging) })
    expect(themed[4].z).toBe(z)
    expect(themed[5]).toBe(data[5])
    expect(themed[6]).toBe(data[6])
    expect(data).toEqual(before)
  })

  it('gives the same figure the other theme on the next draw', () => {
    const data = [{ type: 'scatter', x, y: x, line: { color: '#1f77b4' } }]
    expect((themedData(data, THEME)[0] as typeof data[0]).line.color).toBe(THEME.series[0])
    expect((themedData(data, OTHER_THEME)[0] as typeof data[0]).line.color).toBe(OTHER_THEME.series[0])
  })
})

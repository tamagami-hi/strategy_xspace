import { describe, expect, it } from 'vitest'
import type { ChartTheme } from '../../src/charts/chartTheme'
import { payoffFigure } from '../../src/simulator/payoffFigure'
import { payoffOf } from './payoff'

const THEME = {
  text: 'text',
  soft: 'soft',
  muted: 'muted',
  grid: 'grid',
  axis: 'axis',
  surface: 'surface',
  accent: 'accent',
  gain: 'gain',
  loss: 'loss',
  lossTint: 'loss tint',
  series: ['one', 'two'],
  sequential: [], closest: [],
  diverging: [],
  body: 'body',
  mono: 'mono',
} satisfies ChartTheme

interface Trace {
  name: string
  x: number[]
  y: (number | null)[]
  fillcolor?: string
  line?: { color: string }
}

function traces(figure: ReturnType<typeof payoffFigure>) {
  return figure.data as Trace[]
}

describe('the payoff figure', () => {
  it('splits the expiry payoff into gain and loss areas in rupees, with T+0, the spot and the MTM', () => {
    const payoff = payoffOf()
    const figure = payoffFigure(payoff, 2_500_100, 100_100, THEME)
    const byName = new Map(traces(figure).map((trace) => [trace.name, trace]))
    const gain = byName.get('Gain at expiry')
    const loss = byName.get('Loss at expiry')
    expect(gain?.fillcolor).toBe('gain')
    expect(loss?.fillcolor).toBe('loss')
    expect(gain?.x[0]).toBe(23_000)
    expect(gain?.y.every((value) => value === null || value >= 0)).toBe(true)
    expect(loss?.y.every((value) => value === null || value <= 0)).toBe(true)
    expect(Math.max(...(gain?.y ?? []).map((value) => value ?? 0))).toBe(13_026)
    expect(byName.get('Today (T+0)')?.y[100]).toBe(1_001)
    expect(byName.get('MTM now')).toMatchObject({ x: [25_001], y: [1_001] })
    expect(JSON.stringify(figure.layout)).toContain('25001')
  })

  it('draws no T+0 line when the server gives none, and no areas without an expiry line', () => {
    const noToday = payoffFigure(payoffOf({ t0_pnl_paise: null }), 2_500_100, null, THEME)
    expect(traces(noToday).map((trace) => trace.name)).toEqual(['Gain at expiry', 'Loss at expiry', 'At expiry'])
    expect(traces(payoffFigure(payoffOf({ expiry_pnl_paise: null, t0_pnl_paise: null, spot_paise: null }), null, null, THEME))).toEqual([])
  })
})

import type { Payoff } from '../api/types/payoff'
import type { ChartTheme } from '../charts/chartTheme'
import { compactMargin, rootFontPixels } from '../charts/figures'
import type { Figure } from '../charts/PlotlyFigure'

const PAISE_PER_RUPEE = 100
const AREA_OPACITY = 0.3
const LINE_WIDTH = 2
const MARKER_REM = 0.625

function rupees(paise: number) {
  return paise / PAISE_PER_RUPEE
}

function area(name: string, x: number[], y: number[], colour: string) {
  return { type: 'scatter', mode: 'lines', name, x, y, fill: 'tozeroy', fillcolor: colour, opacity: AREA_OPACITY, line: { width: 0, color: colour }, hoverinfo: 'skip' }
}

function line(name: string, x: number[], y: number[], colour: string, dash = 'solid') {
  return { type: 'scatter', mode: 'lines', name, x, y, line: { color: colour, width: LINE_WIDTH, dash } }
}

function expiryTraces(spots: number[], expiry: number[] | null, theme: ChartTheme) {
  if (expiry === null) {
    return []
  }
  const pnl = expiry.map(rupees)
  return [
    area('Gain at expiry', spots, pnl.map((value) => Math.max(value, 0)), theme.gain),
    area('Loss at expiry', spots, pnl.map((value) => Math.min(value, 0)), theme.loss),
    line('At expiry', spots, pnl, theme.text),
  ]
}

export function payoffFigure(payoff: Payoff, spotPaise: number | null, mtmPaise: number | null, theme: ChartTheme): Figure {
  const { spot_paise: grid, expiry_pnl_paise: expiry, t0_pnl_paise: today } = payoff
  if (grid === null) {
    return { data: [] }
  }
  const spots = grid.map(rupees)
  const t0 = today === null ? [] : [line('Today (T+0)', spots, today.map(rupees), theme.accent, 'dash')]
  const drawn = [...expiryTraces(spots, expiry, theme), ...t0]
  const now =
    spotPaise === null || mtmPaise === null || drawn.length === 0
      ? []
      : [{ type: 'scatter', mode: 'markers', name: 'MTM now', x: [rupees(spotPaise)], y: [rupees(mtmPaise)], marker: { color: theme.accent, size: MARKER_REM * rootFontPixels() } }]
  const spotLine =
    spotPaise === null || drawn.length === 0
      ? []
      : [{ type: 'line', xref: 'x', yref: 'paper', x0: rupees(spotPaise), x1: rupees(spotPaise), y0: 0, y1: 1, line: { color: theme.muted, dash: 'dot' } }]
  return {
    data: [...drawn, ...now],
    layout: {
      margin: compactMargin(),
      showlegend: true,
      legend: { orientation: 'h' },
      shapes: spotLine,
      xaxis: { title: { text: 'Spot, ₹' } },
      yaxis: { title: { text: 'P&L, ₹' }, zeroline: true },
    },
  }
}

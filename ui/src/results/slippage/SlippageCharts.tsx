import { useMemo } from 'react'
import type { SlippageAnalysis, SlippageHour } from '../../api/types/slippage'
import { COMPACT_MARGIN, token } from '../../charts/figures'
import { type Figure, PlotlyFigure } from '../../charts/PlotlyFigure'
import { formatRupees } from '../../format/rupees'
import styles from '../../styles/results.module.css'
import { ChartCard } from '../WorkerChart'

const PAISE_PER_RUPEE = 100
const LEGEND_ROOM = 40

function rupees(paise: number | null) {
  return paise === null ? null : paise / PAISE_PER_RUPEE
}

export function hourName(hour: number) {
  return `${String(hour).padStart(2, '0')}:00`
}

export function hourFigure(rows: SlippageHour[], percentage: boolean): Figure {
  const x = rows.map((row) => hourName(row.hour))
  const measured = {
    type: 'bar',
    name: 'Measured',
    x,
    y: rows.map((row) => rupees(row.slippage_paise)),
    hovertext: rows.map((row) => (row.slippage_paise === null ? 'unknown' : formatRupees(row.slippage_paise))),
    hoverinfo: 'x+name+text',
    marker: { color: token('--color-accent') },
  }
  const taken = {
    type: 'bar',
    name: 'The percentage',
    x,
    y: rows.map((row) => rupees(row.percentage_paise)),
    hovertext: rows.map((row) => (row.percentage_paise === null ? '' : formatRupees(row.percentage_paise))),
    hoverinfo: 'x+name+text',
    marker: { color: token('--color-muted') },
  }
  return {
    data: percentage ? [measured, taken] : [measured],
    layout: {
      barmode: 'group',
      margin: { ...COMPACT_MARGIN, t: LEGEND_ROOM },
      showlegend: percentage,
      legend: { orientation: 'h', x: 0, y: 1, yanchor: 'bottom' },
      xaxis: { type: 'category', automargin: true, title: { text: 'Hour of the fill, IST' } },
      yaxis: { title: { text: 'Slippage, ₹' } },
    },
  }
}

export function spreadFigure(bins: SlippageAnalysis['distribution']['bins']): Figure {
  return {
    data: [
      {
        type: 'bar',
        x: bins.map((bin) => rupees((bin.from_paise + bin.to_paise) / 2)),
        y: bins.map((bin) => bin.fills),
        width: bins.map((bin) => rupees(bin.to_paise - bin.from_paise)),
        hovertext: bins.map((bin) => `${formatRupees(bin.from_paise)} to ${formatRupees(bin.to_paise)}`),
        hoverinfo: 'y+text',
        marker: { color: token('--color-accent') },
      },
    ],
    layout: {
      margin: COMPACT_MARGIN,
      xaxis: { title: { text: "A fill's slippage, ₹" } },
      yaxis: { title: { text: 'Fills' } },
    },
  }
}

function quantiles(spread: SlippageAnalysis['distribution']) {
  const parts: [string, number | null][] = [
    ['lowest', spread.min_paise],
    ['quartile', spread.p25_paise],
    ['median', spread.median_paise],
    ['upper quartile', spread.p75_paise],
    ['95th percentile', spread.p95_paise],
    ['highest', spread.max_paise],
  ]
  return parts.map(([name, paise]) => `${name} ${paise === null ? 'unknown' : formatRupees(paise)}`).join(', ')
}

export function SlippageCharts({ analysis }: { analysis: SlippageAnalysis }) {
  const percentage = analysis.percentage.value !== null
  const byHour = useMemo(() => hourFigure(analysis.by_hour, percentage), [analysis.by_hour, percentage])
  const spread = useMemo(() => spreadFigure(analysis.distribution.bins), [analysis.distribution.bins])
  return (
    <div className={styles.figures}>
      <ChartCard
        title="Slippage by time of day"
        line={
          percentage
            ? 'What the fills met each hour, beside what the percentage takes.'
            : 'What the fills met each hour.'
        }
      >
        <PlotlyFigure label="Slippage by time of day" figure={byHour} />
      </ChartCard>
      <ChartCard title="Distribution of slippage" line={quantiles(analysis.distribution)}>
        <PlotlyFigure label="Distribution of slippage" figure={spread} />
      </ChartCard>
    </div>
  )
}

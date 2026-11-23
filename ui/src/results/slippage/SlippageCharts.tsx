import { useMemo } from 'react'
import type { SlippageAnalysis, SlippageHour } from '../../api/types/slippage'
import { type ChartTheme, useChartTheme } from '../../charts/chartTheme'
import { compactMargin } from '../../charts/figures'
import { type Figure, PlotlyFigure } from '../../charts/PlotlyFigure'
import { formatRupees } from '../../format/rupees'
import styles from '../../styles/results.module.css'
import { ChartCard } from '../WorkerChart'

const PAISE_PER_RUPEE = 100
const LEGEND_ROOM_REM = 2.5

function rupees(paise: number | null) {
  return paise === null ? null : paise / PAISE_PER_RUPEE
}

export function hourName(hour: number) {
  return `${String(hour).padStart(2, '0')}:00`
}

type HourKey = 'slippage_paise' | 'spread_paise' | 'delay_paise' | 'percentage_paise'

type HourSeries = [key: HourKey, name: string, slot: number]

const HOUR_SERIES: HourSeries[] = [
  ['slippage_paise', 'Measured', 0],
  ['spread_paise', 'Spread', 1],
  ['delay_paise', 'Delay', 2],
]

const PERCENTAGE_SERIES: HourSeries = ['percentage_paise', 'The percentage', 3]

function hourBars(rows: SlippageHour[], [key, name, slot]: HourSeries, theme: ChartTheme) {
  return {
    type: 'bar',
    name,
    x: rows.map((row) => hourName(row.hour)),
    y: rows.map((row) => rupees(row[key])),
    hovertext: rows.map((row) => {
      const paise = row[key]
      return paise === null ? 'unknown' : formatRupees(paise)
    }),
    hoverinfo: 'x+name+text',
    marker: { color: theme.series[slot] },
  }
}

export function hourFigure(rows: SlippageHour[], percentage: boolean, theme: ChartTheme): Figure {
  const series = percentage ? [...HOUR_SERIES, PERCENTAGE_SERIES] : HOUR_SERIES
  return {
    data: series.map((each) => hourBars(rows, each, theme)),
    layout: {
      barmode: 'group',
      margin: compactMargin(LEGEND_ROOM_REM),
      showlegend: true,
      legend: { orientation: 'h', x: 0, y: 1, yanchor: 'bottom' },
      xaxis: { type: 'category', automargin: true, title: { text: 'Hour of the fill, IST' } },
      yaxis: { title: { text: 'Slippage, ₹' } },
    },
  }
}

export function spreadFigure(bins: SlippageAnalysis['distribution']['bins'], theme: ChartTheme): Figure {
  return {
    data: [
      {
        type: 'bar',
        x: bins.map((bin) => rupees((bin.from_paise + bin.to_paise) / 2)),
        y: bins.map((bin) => bin.fills),
        width: bins.map((bin) => rupees(bin.to_paise - bin.from_paise)),
        hovertext: bins.map((bin) => `${formatRupees(bin.from_paise)} to ${formatRupees(bin.to_paise)}`),
        hoverinfo: 'y+text',
        marker: { color: theme.series[0] },
      },
    ],
    layout: {
      margin: compactMargin(),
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
  const theme = useChartTheme()
  const byHour = useMemo(() => hourFigure(analysis.by_hour, percentage, theme), [analysis.by_hour, percentage, theme])
  const spread = useMemo(() => spreadFigure(analysis.distribution.bins, theme), [analysis.distribution.bins, theme])
  return (
    <div className={styles.figures}>
      <ChartCard
        title="Slippage by time of day"
        line={
          percentage
            ? 'What the fills met each hour, as the spread and the delay, beside what the percentage takes.'
            : 'What the fills met each hour, as the spread and the delay.'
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

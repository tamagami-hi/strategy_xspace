import { Fragment } from 'react'
import type { Metric, Metrics } from '../api/types'
import { counted } from '../format/counts'
import styles from '../styles/results.module.css'
import { METRIC_GROUPS, type MetricLine, PSR_BENCHMARK } from './metricList'
import { absentText, formatValue, intervalText, metricOf, valueText } from './Tiles'

function partText(part: unknown, unit: string) {
  return typeof part === 'number' ? formatValue(part, unit) : JSON.stringify(part)
}

function shownValue(metric: Metric) {
  const value: unknown = metric.value
  if (Array.isArray(value)) {
    return value.map((part) => partText(part, metric.unit)).join(', ')
  }
  if (typeof value === 'object' && value !== null) {
    return Object.entries(value)
      .map(([name, part]) => `${name} ${partText(part, metric.unit)}`)
      .join(', ')
  }
  return valueText(metric)
}

function Line({
  line,
  metrics,
  capitalPaise,
  benchmarkSharpe,
}: {
  line: MetricLine
  metrics: Metrics
  capitalPaise: number | null
  benchmarkSharpe: number | null
}) {
  const [key, label, basis] = line
  const metric = metricOf(metrics, key)
  const named = key === PSR_BENCHMARK && benchmarkSharpe !== null
  return (
    <tr>
      <td>{named ? `${label} of ${benchmarkSharpe}` : label}</td>
      <td>{metric ? shownValue(metric) : absentText(key, capitalPaise)}</td>
      <td>{metric ? counted(metric.n, basis) : ''}</td>
      <td>{metric ? intervalText(metric) : ''}</td>
    </tr>
  )
}

export function MetricTable({
  metrics,
  capitalPaise,
  benchmarkSharpe = null,
}: {
  metrics: Metrics
  capitalPaise: number | null
  benchmarkSharpe?: number | null
}) {
  return (
    <table aria-label="Every metric" className={styles.metrics}>
      <thead>
        <tr>
          <th>Metric</th>
          <th>Value</th>
          <th>Basis</th>
          <th>Interval</th>
        </tr>
      </thead>
      <tbody>
        {METRIC_GROUPS.map(([group, lines]) => (
          <Fragment key={group}>
            <tr>
              <th scope="row" colSpan={4}>
                {group}
              </th>
            </tr>
            {lines.map((line) => (
              <Line key={line[0]} line={line} metrics={metrics} capitalPaise={capitalPaise} benchmarkSharpe={benchmarkSharpe} />
            ))}
          </Fragment>
        ))}
      </tbody>
    </table>
  )
}

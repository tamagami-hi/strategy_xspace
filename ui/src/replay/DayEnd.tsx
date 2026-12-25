import type { MetricKey } from '../api/types'
import type { LeftOutBy, ReplayEnd, ReplayTraded } from '../api/types/replay'
import { listed } from '../builder/plainParts'
import { WarningIcon } from '../components/icons'
import { causesOf } from '../format/causes'
import { countText, counted } from '../format/counts'
import { vixText } from '../format/numbers'
import { regimeName } from '../format/regimes'
import { formatRupees } from '../format/rupees'
import { UNKNOWN, known } from '../format/unknown'
import { EXCL_BROKERAGE, valueText } from '../results/Tiles'
import { StandIns } from '../components/StandIns'
import { standInsIn } from '../format/standIns'
import { leftOutLabel } from '../results/leftOutLabel'
import styles from '../styles/replay.module.css'
import endStyles from '../styles/replayEnd.module.css'
import { toneOf } from './tone'

interface Shown {
  name: MetricKey
  label: string
  value: number | null
  text: string
}

type TradedFigure = Exclude<keyof ReplayTraded, 'labels'>

const LINES: [MetricKey, TradedFigure, string][] = [
  ['net_pnl', 'net_pnl_paise', 'Net P&L'],
  ['gross_pnl', 'gross_pnl_paise', 'Gross P&L'],
  ['charges', 'charges_paise', 'Charges'],
  ['trades', 'trades', 'Trades'],
]
const TONED: ReadonlySet<MetricKey> = new Set(['net_pnl', 'gross_pnl'])

function excluded(key: MetricKey, labels: string[] | undefined) {
  return key === 'net_pnl' && labels?.includes(EXCL_BROKERAGE) !== false
}

function figuresOf({ summary, traded }: ReplayEnd): Shown[] {
  return LINES.flatMap(([name, field, label]) => {
    if (traded) {
      const value = traded[field]
      return [{ name, label, value, text: known(value, name === 'trades' ? countText : formatRupees) }]
    }
    const metric = summary[name]
    return metric ? [{ name, label, value: metric.value, text: valueText(metric) }] : []
  })
}

interface Said {
  filter: string
  setting: string
  day: string
}

function dteText(dtes: number[]) {
  const sorted = [...dtes].sort((one, two) => one - two)
  const run = sorted.length > 1 && sorted.every((each, index) => index === 0 || each === sorted[index - 1] + 1)
  return run ? `${sorted[0]} to ${sorted[sorted.length - 1]}` : listed(sorted.map(String))
}

function weekdayName(day: string) {
  return `${day.charAt(0).toUpperCase()}${day.slice(1)}`
}

function said(left: LeftOutBy): Said {
  switch (left.filter) {
    case 'excluded_dates':
      return { filter: 'date filter', setting: counted(left.setting.length, 'dates'), day: `${left.day} listed` }
    case 'dte':
      return { filter: 'DTE filter', setting: dteText(left.setting), day: `DTE ${known(left.day, String)}` }
    case 'weekdays':
      return { filter: 'weekday filter', setting: listed(left.setting.map(weekdayName)), day: weekdayName(left.day) }
    case 'vix': {
      const at = left.setting.at === 'entry' ? 'entry' : 'the open'
      const setting = `${left.setting.op} ${vixText(left.setting.value_x100)} at ${at}`
      return { filter: 'VIX filter', setting, day: `VIX ${known(left.day, vixText)}` }
    }
    case 'regimes': {
      const kinds = Object.entries(left.setting)
      const setting = kinds.map(([kind, labels]) => `${regimeName(kind)} ${listed(labels, 'or')}`).join(', ')
      const day = kinds.map(([kind]) => `${regimeName(kind)} ${left.day[kind] ?? UNKNOWN}`).join(', ')
      return { filter: 'regime filter', setting, day }
    }
  }
}

function leftOutText(leftOutBy: readonly LeftOutBy[]): string | null {
  if (leftOutBy.length === 0) {
    return null
  }
  const each = leftOutBy.map(said)
  const filters = listed(each.map(({ filter, setting }) => `${filter} (${setting})`))
  const leaves = each.length === 1 ? 'leaves' : 'leave'
  const days = each.map(({ day }) => day).join(', ')
  return `The strategy's ${filters} ${leaves} this day out (${days}), so a run counts nothing for it.`
}

function Figure({ shown, labels }: { shown: Shown; labels: string[] | undefined }) {
  const { name, label, value, text } = shown
  const tone = TONED.has(name) && typeof value === 'number' ? toneOf(value) : undefined
  return (
    <div role="group" aria-label={label}>
      <span className={styles.label}>{label}</span>{' '}
      <strong className={styles.value} data-tone={tone}>
        {text}
      </strong>
      {excluded(name, labels) && <span className={styles.basis}> {EXCL_BROKERAGE}</span>}
    </div>
  )
}

export function DayEnd({ end }: { end: ReplayEnd }) {
  const { traded } = end
  const why = causesOf(traded ? (end.traded_unknown ?? end.unknown) : end.unknown, 'net_pnl')
  const labels = traded?.labels ?? end.summary.labels
  const leftOut = leftOutText(end.left_out_by ?? [])
  const unpriced = leftOutLabel({ labels })
  return (
    <div role="status" aria-label="End of the day" className={styles.ended}>
      <strong>The day has ended</strong>
      <div className={styles.figures}>
        {figuresOf(end).map((shown) => (
          <Figure key={shown.name} shown={shown} labels={labels} />
        ))}
      </div>
      {leftOut && <p className={endStyles.leftOut}>{leftOut}</p>}
      <StandIns notes={standInsIn(labels)} isRun />
      {unpriced && <p className={endStyles.leftOut}>{unpriced}</p>}
      {why && (
        <p className={styles.why}>
          <WarningIcon />
          <span>{why}</span>
        </p>
      )}
    </div>
  )
}

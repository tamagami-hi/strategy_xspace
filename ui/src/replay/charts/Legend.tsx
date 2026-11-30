import styles from '../../styles/replayCharts.module.css'
import { type Candle, isGapped } from './candles'
import { priceText } from './paneChart'
import { strikeText } from '../../format/strike'
import type { LegendLine } from './useStrategyDrawing'

export interface Reading {
  candle: Candle
  before: number | null
  strike: number | null
}

export interface LegendVwap {
  value: number | null | undefined
  colour: string
  failed?: Error | null
  title?: string
}

const PERCENT = 100
const EMPTY = '\u00a0'

function toneOf(change: number) {
  return change === 0 ? undefined : change > 0 ? 'gain' : 'loss'
}

function changeText(change: number, before: number) {
  const sign = change > 0 ? '+' : ''
  return `${sign}${priceText(change)} (${sign}${((change / before) * PERCENT).toFixed(2)}%)`
}

function vwapText({ value }: LegendVwap) {
  if (value === undefined) {
    return EMPTY
  }
  return `VWAP ${value === null ? 'unknown' : priceText(value)}`
}

function gapText(seconds: number, width: number) {
  return `${seconds} of ${width} seconds captured`
}

function LineRows({ lines }: { lines: readonly LegendLine[] }) {
  if (lines.length === 0) {
    return null
  }
  return (
    <ul className={styles.legendLines} aria-label="The strategy's lines">
      {lines.map((line) => (
        <li key={line.key} style={{ color: line.colour }} data-live={line.live}>
          {`${line.title} ${line.value === null ? 'unknown' : priceText(line.value)}, ${line.live ? 'in force' : 'not in force'}`}
        </li>
      ))}
    </ul>
  )
}

function VwapSlot({ vwap }: { vwap: LegendVwap }) {
  if (vwap.failed) {
    return (
      <span role="alert" data-vwap="" className={styles.legendVwap} style={{ color: vwap.colour }} title={vwap.title}>
        VWAP could not be read: {vwap.failed.message}
      </span>
    )
  }
  return (
    <span data-vwap="" className={styles.legendVwap} style={{ color: vwap.colour }} title={vwap.title}>
      {vwapText(vwap)}
    </span>
  )
}

export function Legend({
  name,
  reading,
  priced = true,
  width,
  position,
  candles,
  vwap,
  strikeSlot = false,
  lines = [],
}: {
  name: string
  reading: Reading | null
  priced?: boolean
  width: number
  position: number
  candles: boolean
  vwap?: LegendVwap
  strikeSlot?: boolean
  lines?: readonly LegendLine[]
}) {
  if (reading === null) {
    return (
      <>
        <p className={styles.legend}>
          <strong>{name}</strong>
          {priced && <span className={styles.legendNote}>no price yet</span>}
          {vwap?.failed && <VwapSlot vwap={vwap} />}
        </p>
        <LineRows lines={lines} />
      </>
    )
  }
  const { candle, before, strike } = reading
  const change = before === null || before === 0 ? null : candle.close - before
  const gapped = candles && width > 1
  return (
    <>
      <p className={styles.legend}>
        <strong>{name}</strong>
        {(strikeSlot || strike !== null) && (
        <span className={`${styles.legendNote} ${styles.legendStrike}`}>{strike === null ? EMPTY : `strike ${strikeText(strike)}`}</span>
      )}
      {candles &&
        ([
          ['O', candle.open],
          ['H', candle.high],
          ['L', candle.low],
        ] as const).map(([letter, value]) => (
          <span key={letter} className={`${styles.legendMore} ${styles.legendPrice}`}>
            <abbr title={{ O: 'open', H: 'high', L: 'low' }[letter]}>{letter}</abbr> {priceText(value)}
          </span>
        ))}
      <span className={styles.legendPrice}>
        {candles && <abbr title="close">C</abbr>} {priceText(candle.close)}
      </span>
      <span className={styles.legendChange} data-tone={change === null ? undefined : toneOf(change)}>
        {change === null || before === null ? EMPTY : changeText(change, before)}
      </span>
      {vwap !== undefined && <VwapSlot vwap={vwap} />}
      {gapped && (
        <span className={`${styles.legendNote} ${styles.legendMore} ${styles.legendGap}`} style={{ minWidth: `${gapText(width - 1, width).length}ch` }}>
          {isGapped(candle, width, position) ? gapText(candle.seconds, width) : EMPTY}
        </span>
      )}
      </p>
      <LineRows lines={lines} />
    </>
  )
}

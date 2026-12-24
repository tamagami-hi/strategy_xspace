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
const VOLUME = new Intl.NumberFormat('en-IN')
const WIDEST_VOLUME = 'Vol 99,99,99,999'

function toneOf(change: number) {
  return change === 0 ? undefined : change > 0 ? 'gain' : 'loss'
}

function changeOf(close: number, before: number | null, pnl: boolean) {
  return before === null || (before === 0 && !pnl) ? null : close - before
}

function changeText(change: number, before: number, pnl: boolean) {
  const sign = change > 0 ? '+' : ''
  const moved = `${sign}${priceText(change)}`
  return pnl ? moved : `${moved} (${sign}${((change / Math.abs(before)) * PERCENT).toFixed(2)}%)`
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

function mergedText(seconds: number, width: number, step: number) {
  const held = seconds / step
  const whole = width / step
  return held === whole ? `merged from ${whole} minute candles` : `merged from ${held} of ${whole} minute candles`
}

function GapSlot({ candle, width, position, step }: { candle: Candle; width: number; position: number; step: number }) {
  const merging = step > 1
  const widest = merging ? mergedText(width - step, width, step) : gapText(width - 1, width)
  const shown = merging ? mergedText(candle.seconds, width, step) : isGapped(candle, width, position) ? gapText(candle.seconds, width) : EMPTY
  return (
    <span className={`${styles.legendNote} ${styles.legendMore} ${styles.legendGap}`} style={{ minWidth: `${widest.length}ch` }}>
      {shown}
    </span>
  )
}

function VolumeSlot({ volume }: { volume: number | null }) {
  return (
    <span className={`${styles.legendNote} ${styles.legendMore} ${styles.legendGap}`} style={{ minWidth: `${WIDEST_VOLUME.length}ch` }}>
      {`Vol ${volume === null ? 'unknown' : VOLUME.format(volume)}`}
    </span>
  )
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
  step = 1,
  vwap,
  strikeSlot = false,
  pnl = false,
  lines = [],
}: {
  name: string
  reading: Reading | null
  priced?: boolean
  width: number
  position: number
  candles: boolean
  step?: number
  vwap?: LegendVwap
  strikeSlot?: boolean
  pnl?: boolean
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
  const change = changeOf(candle.close, before, pnl)
  const gapped = candles && width > step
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
        {change === null || before === null ? EMPTY : changeText(change, before, pnl)}
      </span>
      {vwap !== undefined && <VwapSlot vwap={vwap} />}
      {gapped && <GapSlot candle={candle} width={width} position={position} step={step} />}
      {candle.volume !== undefined && <VolumeSlot volume={candle.volume} />}
      </p>
      <LineRows lines={lines} />
    </>
  )
}

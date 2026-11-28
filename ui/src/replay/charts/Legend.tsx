import styles from '../../styles/replayCharts.module.css'
import { type Candle, isGapped } from './candles'
import { priceText } from './paneChart'
import { strikeText } from '../../format/strike'

export interface Reading {
  candle: Candle
  before: number | null
  strike: number | null
}

export interface LegendVwap {
  value: number | null | undefined
  colour: string
}

const PERCENT = 100

function toneOf(change: number) {
  return change === 0 ? undefined : change > 0 ? 'gain' : 'loss'
}

function changeText(change: number, before: number) {
  const sign = change > 0 ? '+' : ''
  return `${sign}${priceText(change)} (${sign}${((change / before) * PERCENT).toFixed(2)}%)`
}

function vwapText(value: number | null | undefined) {
  if (value === undefined) {
    return ''
  }
  return value === null ? 'VWAP unknown' : `VWAP ${priceText(value)}`
}

export function Legend({
  name,
  reading,
  width,
  position,
  candles,
  vwap,
}: {
  name: string
  reading: Reading | null
  width: number
  position: number
  candles: boolean
  vwap?: LegendVwap
}) {
  if (reading === null) {
    return (
      <p className={styles.legend}>
        <strong>{name}</strong>
        <span className={styles.legendNote}>no price yet</span>
      </p>
    )
  }
  const { candle, before, strike } = reading
  const change = before === null || before === 0 ? null : candle.close - before
  return (
    <p className={styles.legend}>
      <strong>{name}</strong>
      {strike !== null && <span className={styles.legendNote}>strike {strikeText(strike)}</span>}
      {candles &&
        ([
          ['O', candle.open],
          ['H', candle.high],
          ['L', candle.low],
        ] as const).map(([letter, value]) => (
          <span key={letter} className={styles.legendMore}>
            <abbr title={{ O: 'open', H: 'high', L: 'low' }[letter]}>{letter}</abbr> {priceText(value)}
          </span>
        ))}
      <span>
        {candles && <abbr title="close">C</abbr>} {priceText(candle.close)}
      </span>
      <span className={styles.legendChange} data-tone={change === null ? undefined : toneOf(change)}>
        {change === null || before === null ? '' : changeText(change, before)}
      </span>
      {vwap !== undefined && (
        <span data-vwap="" className={styles.legendVwap} style={{ color: vwap.colour }}>
          {vwapText(vwap.value)}
        </span>
      )}
      {candles && isGapped(candle, width, position) && (
        <span className={`${styles.legendNote} ${styles.legendMore}`}>{`${candle.seconds} of ${width} seconds captured`}</span>
      )}
    </p>
  )
}

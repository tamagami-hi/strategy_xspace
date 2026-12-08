import type { TradeCandle } from '../api/types'
import { formatRupees } from '../format/rupees'
import { istTime } from '../format/time'
import { UNKNOWN } from '../format/unknown'
import styles from '../styles/candles.module.css'

type Point = TradeCandle['point']

const POINTS: [Point, string][] = [
  ['open', 'O'],
  ['high', 'H'],
  ['low', 'L'],
  ['close', 'C'],
]

const FRAMES: Record<TradeCandle['frame'], [string, string]> = {
  open: ['open', 'its open'],
  next_open: ['next open', "the next minute's open"],
  extreme_1: ['1st extreme', 'its first extreme'],
  extreme_2: ['2nd extreme', 'its second extreme'],
  close: ['close', 'its close'],
}

function bare(paise: number) {
  return formatRupees(paise).replace('₹', '')
}

function filledAt(candle: TradeCandle) {
  const { between } = candle
  if (!between) {
    return `at ${FRAMES[candle.frame][1]}, the ${candle.point}`
  }
  const along = between.fraction.toFixed(2)
  return `between ${FRAMES[between.from][1]} and ${FRAMES[candle.frame][1]}, ${along} of the way, where the exit crossed`
}

function frameText(candle: TradeCandle) {
  const { between } = candle
  if (!between) {
    return FRAMES[candle.frame][0]
  }
  return `between ${FRAMES[between.from][0]} and ${FRAMES[candle.frame][0]} (${between.fraction.toFixed(2)})`
}

function said(candle: TradeCandle) {
  const prices = POINTS.map(([point]) => `${point} ${formatRupees(candle[point])}`).join(', ')
  return `${istTime(candle.minute_start)} candle: ${prices}; filled ${filledAt(candle)}`
}

export function CandleCell({ candle }: { candle: TradeCandle | null | undefined }) {
  if (!candle) {
    return UNKNOWN
  }
  return (
    <span className={styles.candle} aria-label={said(candle)} title={said(candle)}>
      <span className={styles.when}>
        {istTime(candle.minute_start)} · {frameText(candle)}
      </span>
      <span className={styles.prices}>
        {POINTS.map(([point, letter]) => {
          const text = `${letter} ${bare(candle[point])}`
          return point === candle.point ? (
            <mark key={point} className={styles.used}>
              {text}
            </mark>
          ) : (
            <span key={point}>{text}</span>
          )
        })}
      </span>
    </span>
  )
}

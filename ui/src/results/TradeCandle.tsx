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

function said(candle: TradeCandle) {
  const prices = POINTS.map(([point]) => `${point} ${formatRupees(candle[point])}`).join(', ')
  return `${istTime(candle.minute_start)} candle: ${prices}; filled at ${FRAMES[candle.frame][1]}, the ${candle.point}`
}

export function CandleCell({ candle }: { candle: TradeCandle | null | undefined }) {
  if (!candle) {
    return UNKNOWN
  }
  return (
    <span className={styles.candle} aria-label={said(candle)} title={said(candle)}>
      <span className={styles.when}>
        {istTime(candle.minute_start)} · {FRAMES[candle.frame][0]}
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

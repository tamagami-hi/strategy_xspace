import { type KeyboardEvent, useRef, useState } from 'react'
import { UNKNOWN } from '../../format/unknown'
import styles from '../../styles/summary.module.css'
import { type Period, barsScale } from './periods'
import { wholeRupees } from './words'

const MOST_CAPTIONS = 12
const BETWEEN_NAMES = 1
const WHOLE = 100

function captioned(periods: Period[]) {
  const known = periods.flatMap(({ paise }) => (paise === null ? [] : [paise]))
  if (periods.length <= MOST_CAPTIONS) {
    return new Set(known)
  }
  return new Set([Math.max(...known), Math.min(...known)])
}

function barAt(key: string, at: number, last: number) {
  const moved: Record<string, number> = { ArrowLeft: Math.max(at - 1, 0), ArrowRight: Math.min(at + 1, last), Home: 0, End: last }
  return moved[key]
}

export function PeriodBars({
  label,
  periods,
  room,
  onOpen,
}: {
  label: string
  periods: Period[]
  room: number
  onOpen: (period: Period) => void
}) {
  const { low, high, ticks } = barsScale(periods.flatMap(({ paise }) => (paise === null ? [] : [paise])))
  const share = (paise: number) => (Math.abs(paise) / (high - low)) * WHOLE
  const at = (paise: number) => ((paise - low) / (high - low)) * WHOLE
  const captions = captioned(periods)
  const columns = useRef<(HTMLButtonElement | null)[]>([])
  const last = periods.length - 1
  const [chosen, setChosen] = useState(0)
  const stop = Math.min(chosen, last)
  const onKey = (event: KeyboardEvent) => {
    const next = barAt(event.key, stop, last)
    if (next !== undefined) {
      event.preventDefault()
      columns.current[next]?.focus()
    }
  }
  const longest = Math.max(...periods.map(({ name }) => name.length)) + BETWEEN_NAMES
  const every = Math.max(1, Math.ceil((periods.length * longest) / room))
  return (
    <div className={styles.bars} role="group" aria-label={label}>
      <div className={styles.ticks} aria-hidden>
        {ticks.map((tick) => (
          <span key={tick} style={{ bottom: `${at(tick)}%` }} data-zero={tick === 0 || undefined}>
            {wholeRupees(tick)}
          </span>
        ))}
      </div>
      <div className={styles.columns} onKeyDown={onKey}>
        <div className={styles.rules} aria-hidden>
          {ticks.map((tick) => (
            <span key={tick} style={{ bottom: `${at(tick)}%` }} data-zero={tick === 0 || undefined} />
          ))}
        </div>
        {periods.map((period, index) => {
          const { key, name, title, paise } = period
          const lost = paise !== null && paise < 0
          return (
            <button
              key={key}
              ref={(column) => {
                columns.current[index] = column
              }}
              type="button"
              tabIndex={index === stop ? 0 : -1}
              onFocus={() => setChosen(index)}
              className={styles.column}
              aria-label={`${title}: ${paise === null ? UNKNOWN : wholeRupees(paise)}. Open its trades`}
              title={`${title}: ${paise === null ? UNKNOWN : wholeRupees(paise)}`}
              onClick={() => onOpen(period)}
            >
              <span className={styles.well}>
                {paise === null ? (
                  <span className={styles.lacking} style={{ bottom: `${at(0)}%` }}>
                    ?
                  </span>
                ) : (
                  <span
                    className={styles.bar}
                    data-tone={lost ? 'loss' : 'gain'}
                    style={{ height: `${share(paise)}%`, bottom: `${at(Math.min(paise, 0))}%` }}
                  >
                    {captions.has(paise) && <span className={styles.caption}>{wholeRupees(paise)}</span>}
                  </span>
                )}
              </span>
              <span className={styles.name}>{index % every === 0 ? name : ''}</span>
            </button>
          )
        })}
      </div>
    </div>
  )
}

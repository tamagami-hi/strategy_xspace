import { UNKNOWN } from '../../format/unknown'
import styles from '../../styles/summary.module.css'
import { type Period, barsScale } from './periods'
import { wholeRupees } from './words'

const MOST_CAPTIONS = 12
const MOST_NAMES = 12
const WHOLE = 100

function captioned(periods: Period[]) {
  const known = periods.flatMap(({ paise }) => (paise === null ? [] : [paise]))
  if (periods.length <= MOST_CAPTIONS) {
    return new Set(known)
  }
  return new Set([Math.max(...known), Math.min(...known)])
}

export function PeriodBars({
  label,
  periods,
  onOpen,
}: {
  label: string
  periods: Period[]
  onOpen: (period: Period) => void
}) {
  const { low, high, ticks } = barsScale(periods.flatMap(({ paise }) => (paise === null ? [] : [paise])))
  const share = (paise: number) => (Math.abs(paise) / (high - low)) * WHOLE
  const at = (paise: number) => ((paise - low) / (high - low)) * WHOLE
  const captions = captioned(periods)
  const every = Math.max(1, Math.ceil(periods.length / MOST_NAMES))
  return (
    <div className={styles.bars} role="group" aria-label={label}>
      <div className={styles.ticks} aria-hidden>
        {ticks.map((tick) => (
          <span key={tick} style={{ bottom: `${at(tick)}%` }} data-zero={tick === 0 || undefined}>
            {wholeRupees(tick)}
          </span>
        ))}
      </div>
      <div className={styles.columns}>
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
              type="button"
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

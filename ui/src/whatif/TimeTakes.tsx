import type { TimeAlone, WhatIfOffer, WhatIfSetting } from '../api/types/whatif'
import { formatRupees } from '../format/rupees'
import { istTime } from '../format/time'
import { known } from '../format/unknown'
import styles from '../styles/whatIfTime.module.css'
import { type Taken, type Takings, splitText, takenBy, whyNoTime } from './timeWords'

const WHOLE = 100

function Split({ time }: { time: TimeAlone }) {
  const { price_paise: price, worth_now_paise: worth } = time
  return (
    <div className={styles.split}>
      <p className={styles.said}>{splitText(time)}</p>
      {price !== null && worth !== null && price > 0 && (
        <div className={styles.splitBar} aria-hidden="true">
          {worth > 0 && <span className={styles.worth} style={{ inlineSize: `${(worth / price) * WHOLE}%` }} />}
          <span className={styles.value} />
        </div>
      )}
      <p className={styles.small}>Worth now is what it would pay if it settled at the forward of {istTime(time.ts)}; time value is the rest.</p>
    </div>
  )
}

function Row({ heading, goes, share, detail, good }: Omit<Taken, 'key'>) {
  return (
    <li className={styles.row}>
      <h4>{heading}</h4>
      <strong className={styles.goes}>{known(goes, formatRupees)}</strong>
      <span className={styles.track} aria-hidden="true">
        <span style={{ inlineSize: `${Math.min(WHOLE, Math.max(0, share ?? 0))}%` }} />
      </span>
      {detail && <span className={styles.detail}>{detail}</span>}
      <span className={styles.good}>{good}</span>
    </li>
  )
}

function Horizons({ rows, never }: Takings) {
  return (
    <>
      <p className={styles.said}>
        This goes if the index is then where it is now, after its usual ups and downs. Whoever sold it keeps it only then.
      </p>
      <ul aria-label="What goes, and by when" className={styles.rows}>
        {rows.map(({ key, heading, goes, share, detail, good }) => (
          <Row key={key} heading={heading} goes={goes} share={share} detail={detail} good={good} />
        ))}
      </ul>
      <p className={styles.small}>
        {never && `${never} `}The move beside a figure gives it back to whoever bought, and takes it from whoever sold.
      </p>
    </>
  )
}

export function TimeTakes({ time, lot, offer, setting }: { time: TimeAlone; lot: number | null; offer: WhatIfOffer; setting: WhatIfSetting }) {
  return (
    <section aria-label="What time alone takes" className={styles.block}>
      <h3>What time alone takes</h3>
      <Split time={time} />
      {time.trusted === true ? <Horizons {...takenBy(time, setting, lot)} /> : <p className={styles.held}>{whyNoTime(time, offer, setting)}</p>}
    </section>
  )
}

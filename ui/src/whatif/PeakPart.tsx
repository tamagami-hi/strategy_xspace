import type { PeakSince, WhatIfReason, WhatIfSetting } from '../api/types/whatif'
import styles from '../styles/whatIfTime.module.css'
import { SPREAD, backAtTheLevel, buyerText, dayText, peakText, sellerText, wasAtTheMoney, wentParts, whyNoWorth, whyNotSplit, whyWithheld } from './peakWords'
import { reasonWords } from './reasonWords'

const WHOLE = 100

function Sides({ peak }: { peak: PeakSince }) {
  const buyer = buyerText(peak)
  const seller = sellerText(peak)
  if (buyer === null || seller === null) {
    return null
  }
  return (
    <>
      <dl className={styles.sides}>
        <div>
          <dt>To a buyer</dt>
          <dd>{buyer}</dd>
        </div>
        <div>
          <dt>To a seller</dt>
          <dd>{seller}</dd>
        </div>
      </dl>
      <p className={styles.small}>{SPREAD}</p>
    </>
  )
}

function Went({ peak }: { peak: PeakSince }) {
  const parts = wentParts(peak)
  const why = whyNotSplit(peak)
  if (why !== null) {
    return <p className={styles.small}>{why}</p>
  }
  if (parts.length === 0) {
    return null
  }
  return (
    <ul aria-label="Where it went" className={styles.went}>
      {parts.map(({ key, rupees, because, share }) => (
        <li key={key}>
          <strong>{rupees}</strong> <span>{because}</span>
          <span className={styles.track} aria-hidden="true">
            <span style={{ inlineSize: `${share * WHOLE}%` }} />
          </span>
        </li>
      ))}
    </ul>
  )
}

function BackThere({ peak }: { peak: PeakSince }) {
  const sentences = backAtTheLevel(peak)
  if (sentences.length === 0) {
    return <p className={styles.small}>{whyNoWorth(peak)}</p>
  }
  return (
    <ul aria-label="If the index is back there" className={styles.went}>
      {sentences.map(({ key, words }) => (
        <li key={key} className={styles.sentence}>
          {words}
        </li>
      ))}
    </ul>
  )
}

function Shown({ peak, contract, setting }: { peak: PeakSince; contract: string; setting: WhatIfSetting }) {
  return (
    <>
      <p className={styles.said}>{peakText(peak)}</p>
      {wasAtTheMoney(peak, contract, setting) && <p className={styles.said}>This comes back only if the index does.</p>}
      <p className={styles.small}>{dayText(peak)}</p>
      <Sides peak={peak} />
      <Went peak={peak} />
      <BackThere peak={peak} />
    </>
  )
}

export function PeakPart({
  peak,
  contract,
  setting,
  reason,
}: {
  peak: PeakSince | null
  contract: string
  setting: WhatIfSetting
  reason: WhatIfReason | undefined
}) {
  if (peak === null && reason === 'no_fast_move') {
    return null
  }
  const held = peak === null ? `The peak is not known: ${reasonWords(reason)}.` : whyWithheld(peak, contract)
  return (
    <section aria-label="The peak" className={styles.block}>
      <h3>The peak</h3>
      {held !== null && <p className={styles.held}>{held}</p>}
      {held === null && peak !== null && <Shown peak={peak} contract={contract} setting={setting} />}
    </section>
  )
}

import type { LiveSnapshot } from '../../api/types/live'
import type { WhatIfOffer } from '../../api/types/whatif'
import styles from '../../styles/whatIf.module.css'
import type { Question } from '../../whatif/address'
import { rememberedStart } from '../../whatif/remembered'
import { NOT_TESTED, WHAT_IT_DOES, whyNothingIsOffered } from '../../whatif/words'
import { olderRuleOf, wholeQuestion } from './useAddress'
import { whyNoStart } from './startDays'
import type { WhatIf } from './useWhatIf'

export function questionWords({ underlying, date, minute }: Question) {
  return `${underlying}, ${date}, from ${minute}`
}

interface BeforeStartProps {
  offer: WhatIfOffer | undefined
  question: Question
  closes: string | null
  start: WhatIf['start']
  snapshots: readonly LiveSnapshot[]
  onSnapshot: (underlying: string) => void
}

function whyNot(offer: WhatIfOffer | undefined, question: Question) {
  return offer === undefined || offer.rule === null || question.date === '' ? null : whyNoStart(offer, question)
}

export function BeforeStart({ offer, question, closes, start, snapshots, onSnapshot }: BeforeStartProps) {
  const last = rememberedStart()
  const again = last && wholeQuestion(last)
  const why = whyNot(offer, question)
  const nothing = whyNothingIsOffered(offer)
  return (
    <div className={styles.before}>
      {nothing !== null && <p role="status">{nothing}</p>}
      {closes !== null && <p>{closes}</p>}
      {why !== null && <p>{why}</p>}
      <p>{WHAT_IT_DOES}</p>
      <p className={styles.untested}>{NOT_TESTED}</p>
      {last !== null && again !== null && offer?.rule !== null && (
        <button type="button" onClick={() => void start(again, last.seed, olderRuleOf(last, offer))}>
          The last start again: {questionWords(again)}
        </button>
      )}
      {snapshots.map(({ underlying, date }) => (
        <button key={underlying} type="button" onClick={() => onSnapshot(underlying)}>
          The last live picture: {underlying}, {date}
        </button>
      ))}
    </div>
  )
}

import type { WhatIfOffer } from '../../api/types/whatif'
import styles from '../../styles/whatIf.module.css'
import type { Question } from '../../whatif/address'
import { rememberedStart } from '../../whatif/remembered'
import { NOT_TESTED, NO_RULE, WHAT_IT_DOES } from '../../whatif/words'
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
}

function whyNot(offer: WhatIfOffer | undefined, question: Question) {
  return offer === undefined || offer.rule === null || question.date === '' ? null : whyNoStart(offer, question)
}

export function BeforeStart({ offer, question, closes, start }: BeforeStartProps) {
  const last = rememberedStart()
  const again = last && wholeQuestion(last)
  const why = whyNot(offer, question)
  return (
    <div className={styles.before}>
      {offer?.rule === null && <p role="status">{NO_RULE}</p>}
      {closes !== null && <p>{closes}</p>}
      {why !== null && <p>{why}</p>}
      <p>{WHAT_IT_DOES}</p>
      <p className={styles.untested}>{NOT_TESTED}</p>
      {last !== null && again !== null && offer?.rule !== null && (
        <button type="button" onClick={() => void start(again, last.seed, olderRuleOf(last, offer))}>
          The last start again: {questionWords(again)}
        </button>
      )}
    </div>
  )
}

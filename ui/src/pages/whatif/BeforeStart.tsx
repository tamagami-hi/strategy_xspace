import type { WhatIfOffer } from '../../api/types/whatif'
import styles from '../../styles/whatIf.module.css'
import type { Question } from '../../whatif/address'
import { rememberedStart } from '../../whatif/remembered'
import { NOT_TESTED, NO_RULE, WHAT_IT_DOES } from '../../whatif/words'
import { olderRuleOf, wholeQuestion } from './useAddress'
import type { WhatIf } from './useWhatIf'

export function questionWords({ underlying, date, minute }: Question) {
  return `${underlying}, ${date}, from ${minute}`
}

export function BeforeStart({ offer, closes, start }: { offer: WhatIfOffer | undefined; closes: string | null; start: WhatIf['start'] }) {
  const last = rememberedStart()
  const again = last && wholeQuestion(last)
  return (
    <div className={styles.before}>
      {offer?.rule === null && <p role="status">{NO_RULE}</p>}
      {closes !== null && <p>{closes}</p>}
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

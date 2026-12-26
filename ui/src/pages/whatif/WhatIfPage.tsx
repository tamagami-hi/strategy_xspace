import { useSearch } from '@tanstack/react-router'
import { type CSSProperties, useState } from 'react'
import { hasOptionChain, minutesOnly } from '../../api/catalogue'
import { isFirstRead } from '../../api/queries/firstRead'
import { useUnderlyings } from '../../api/queries/strategies'
import { useWhatIfOffer } from '../../api/queries/whatif'
import type { UnderlyingEntry } from '../../api/types'
import { ReadFailure } from '../../components/ReadFailure'
import { useKeptReplay } from '../../replay/replayStore'
import components from '../../styles/components.module.css'
import styles from '../../styles/whatIf.module.css'
import chartStyles from '../../styles/whatIfCharts.module.css'
import type { Question } from '../../whatif/address'
import { SHARE_VARIABLE } from '../../whatif/Divider'
import { rememberedView } from '../../whatif/remembered'
import { Problems } from '../admin/Problems'
import { PageHeader } from '../shell/PageHeader'
import { BeforeStart, questionWords } from './BeforeStart'
import { QuestionForm } from './QuestionForm'
import { WhatIfDesk } from './WhatIfDesk'
import { useAddress } from './useAddress'
import { useQuestion } from './useQuestion'
import { useWhatIf, wouldClose } from './useWhatIf'

const NO_ENTRIES: readonly UnderlyingEntry[] = []

function canAsk(entry: UnderlyingEntry) {
  return hasOptionChain(entry) || (entry.kind === 'index' && minutesOnly(entry))
}

function Opening({ question }: { question: Question }) {
  const [{ share }] = useState(rememberedView)
  return (
    <div className={chartStyles.split} style={{ [SHARE_VARIABLE]: `${share}%` } as CSSProperties}>
      <p role="status" className={styles.opening}>
        Opening {questionWords(question)}…
      </p>
    </div>
  )
}

export function WhatIfPage() {
  const address = useSearch({ from: '/signed/what-if' })
  const whatIf = useWhatIf()
  const { replay: kept } = useKeptReplay()
  const { session, begun, busy, start } = whatIf
  const catalogue = useUnderlyings()
  const entries = catalogue.data?.underlyings.filter(canAsk) ?? NO_ENTRIES
  const [question, setQuestion] = useQuestion(address, begun?.question ?? null, entries.at(0)?.name ?? '')
  const offered = useWhatIfOffer(question.underlying === '' ? null : question.underlying)
  const offer = offered.data
  useAddress(address, offer, whatIf)
  const isReading = isFirstRead(catalogue) || (question.underlying !== '' && isFirstRead(offered))
  const isOnDesk = session !== null && begun !== null && offer !== undefined
  const fills = isOnDesk || busy
  const form = (
    <QuestionForm {...{ entries, offer, question, busy }} begun={begun !== null} onQuestion={setQuestion} onStart={() => void start(question)} />
  )
  return (
    <section className={styles.page} aria-label="What if" data-watching={fills} data-fills-window={fills}>
      {fills ? (
        <h1 className={components.visuallyHidden}>What if</h1>
      ) : (
        <PageHeader title="What if" meta={<span>How the rest of a past day could have gone</span>} />
      )}
      {isOnDesk ? (
        <WhatIfDesk key={session.id} {...{ session, begun, offer, whatIf }} question={form} />
      ) : (
        <div className={styles.desk}>
          <div className={styles.row}>{form}</div>
          <Problems error={whatIf.problem} />
          <ReadFailure what="The underlyings" query={catalogue} />
          <ReadFailure what="What can be started" query={offered} />
          {isReading && <p role="status">Reading what can be started…</p>}
          {busy ? <Opening question={question} /> : <BeforeStart offer={offer} closes={wouldClose(kept, question)} start={start} />}
        </div>
      )}
    </section>
  )
}

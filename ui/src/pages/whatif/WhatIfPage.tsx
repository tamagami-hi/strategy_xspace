import { useNavigate, useSearch } from '@tanstack/react-router'
import { type CSSProperties, type ReactNode, useRef, useState } from 'react'
import { hasOptionChain, minutesOnly } from '../../api/catalogue'
import { isFirstRead } from '../../api/queries/firstRead'
import { useUnderlyings } from '../../api/queries/strategies'
import { useWhatIfOffer } from '../../api/queries/whatif'
import type { UnderlyingEntry } from '../../api/types'
import type { LiveSnapshot } from '../../api/types/live'
import { ReadFailure } from '../../components/ReadFailure'
import { useKeptReplay } from '../../replay/replayStore'
import components from '../../styles/components.module.css'
import styles from '../../styles/whatIf.module.css'
import chartStyles from '../../styles/whatIfCharts.module.css'
import { type WhatIfAddress, addressOf } from '../../whatif/address'
import { SHARE_VARIABLE } from '../../whatif/Divider'
import { chosenIndex } from '../../whatif/live/liveDay'
import { rememberedView } from '../../whatif/remembered'
import { Problems } from '../admin/Problems'
import { PageHeader } from '../shell/PageHeader'
import { BeforeStart, questionWords } from './BeforeStart'
import { DataLine } from './DataLine'
import { LiveBefore } from './LiveBefore'
import { LiveLine, SnapshotLine } from './LiveLine'
import { QuestionForm } from './QuestionForm'
import { WhatIfDesk } from './WhatIfDesk'
import { whyRefused } from './startDays'
import { useAddress } from './useAddress'
import { useLiveDay } from './useLiveDay'
import { useQuestion } from './useQuestion'
import { useWhatIf, wouldClose } from './useWhatIf'

const NO_ENTRIES: readonly UnderlyingEntry[] = []
const NO_SNAPSHOTS: readonly LiveSnapshot[] = []

function canAsk(entry: UnderlyingEntry) {
  return hasOptionChain(entry) || (entry.kind === 'index' && minutesOnly(entry))
}

function Opening({ what }: { what: string }) {
  const [{ share }] = useState(rememberedView)
  return (
    <div className={chartStyles.split} style={{ [SHARE_VARIABLE]: `${share}%` } as CSSProperties}>
      <p role="status" className={styles.opening}>
        Opening {what}…
      </p>
    </div>
  )
}

const PAST = 'How the rest of a past day could have gone'
const TODAY = 'How the rest of today could go'

export function WhatIfPage() {
  const page = useRef<HTMLElement>(null)
  const address = useSearch({ from: '/signed/what-if' })
  const navigate = useNavigate()
  const whatIf = useWhatIf()
  const { replay: kept } = useKeptReplay()
  const { session, begun, busy, start } = whatIf
  const day = useLiveDay(address, whatIf)
  const catalogue = useUnderlyings()
  const entries = catalogue.data?.underlyings.filter(canAsk) ?? NO_ENTRIES
  const [question, setQuestion] = useQuestion(address, begun?.question ?? null, entries.at(0)?.name ?? '')
  const offered = useWhatIfOffer(question.underlying === '' ? null : question.underlying)
  const offer = offered.data
  useAddress(address, offer, whatIf, !day.isShown)
  const go = (search: WhatIfAddress) => void navigate({ to: '/what-if', search })
  const toHistory = () => go(begun === null ? { underlying: question.underlying || undefined } : addressOf(begun.question, begun.setting.seed, begun.setting.rule_version))
  const toLive = (underlying: string) => go({ data: 'live', underlying: underlying || undefined })
  const toReplay = async () => {
    const { held, snapshot, underlying } = day
    const date = held?.date ?? snapshot?.date
    const { data } = await day.offered.refetch()
    const question = held?.whatIf?.question
    if (question !== undefined && data !== undefined && whyRefused(data, question.date, 'seconds') === null) {
      go(addressOf(question))
    } else {
      void navigate({ to: '/replay', search: { date, underlying } })
    }
  }
  const isReading = isFirstRead(catalogue) || (question.underlying !== '' && isFirstRead(offered))
  const { session: open, begun: drawn, offer: from } = day.isShown ? { session: day.held, begun: day.held?.whatIf ?? null, offer: day.offered.data } : { session, begun, offer }
  const isOnDesk = open !== null && drawn !== null && from !== undefined
  const fills = isOnDesk || busy
  const line = (children?: ReactNode) => (
    <DataLine
      status={day.status}
      shut={day.shut}
      isLive={day.isRunning}
      source={question.source}
      onHistory={toHistory}
      onLive={() => toLive(chosenIndex(day.status, question.underlying))}
      onSource={(source) => setQuestion({ ...question, source })}
    >
      {children}
    </DataLine>
  )
  const form = day.isRunning ? (
    line(<LiveLine day={day} onUnderlying={toLive} />)
  ) : (
    <QuestionForm
      {...{ entries, offer, question, busy }}
      begun={drawn !== null}
      onQuestion={setQuestion}
      onStart={() => (day.isShown ? go(addressOf(question)) : void start(question))}
    />
  )
  return (
    <section ref={page} className={styles.page} aria-label="What if" data-watching={fills} data-fills-window={fills}>
      {fills ? (
        <h1 className={components.visuallyHidden}>What if</h1>
      ) : (
        <PageHeader title="What if" meta={<span>{day.isRunning ? TODAY : PAST}</span>} />
      )}
      {!day.isRunning && line(day.isShown && <SnapshotLine day={day} onReplay={() => void toReplay()} />)}
      {isOnDesk ? (
        <WhatIfDesk key={open.id} session={open} begun={drawn} offer={from} whatIf={whatIf} question={form} page={page} />
      ) : (
        <div className={styles.desk}>
          <div className={styles.row}>{form}</div>
          {busy ? (
            <Opening what={day.isShown ? `${day.underlying}, live` : questionWords(question)} />
          ) : day.isShown ? (
            <LiveBefore day={day} problem={whatIf.problem} />
          ) : (
            <>
              <Problems error={whatIf.problem} />
              <ReadFailure what="The underlyings" query={catalogue} />
              <ReadFailure what="What can be started" query={offered} />
              {isReading && <p role="status">Reading what can be started…</p>}
              <BeforeStart {...{ offer, question, start }} closes={wouldClose(kept, question)} snapshots={day.status?.snapshots ?? NO_SNAPSHOTS} onSnapshot={toLive} />
            </>
          )}
        </div>
      )}
    </section>
  )
}

import { useState } from 'react'
import type { ReplayState } from '../api/types/replay'
import { Tabs } from '../components/Tabs'
import type { ReplaySession } from '../replay/useReplaySession'
import styles from '../styles/simulator.module.css'
import layout from '../styles/simulatorDesk.module.css'
import { ActivityTab } from './ActivityTab'
import { AlertsTab } from './AlertsTab'
import { ChartsTab } from './ChartsTab'
import { GreeksTab } from './GreeksTab'
import { LegsTab } from './LegsTab'
import { NOTHING_INCLUDED, NOTHING_PLACED, PayoffTab } from './PayoffTab'
import { useBookPayoff } from './useBookPayoff'
import { useMtmLine } from './useMtmLine'

type RightTab = 'payoff' | 'legs' | 'greeks' | 'charts' | 'alerts' | 'activity'
const RIGHT_TABS: readonly (readonly [RightTab, string])[] = [
  ['payoff', 'Payoff'],
  ['legs', 'Legs'],
  ['greeks', 'Greeks'],
  ['charts', 'Charts'],
  ['alerts', 'Alerts'],
  ['activity', 'Activity'],
]

interface AnalysisSideProps {
  session: ReplaySession
  state: ReplayState
  left: ReadonlySet<number>
}

export function AnalysisSide({ session, state, left }: AnalysisSideProps) {
  const [tab, setTab] = useState<RightTab>('payoff')
  const [timesLot, setTimesLot] = useState(false)
  const book = state.book ?? null
  const alerts = state.alerts ?? []
  const line = useMtmLine(state.ts, book?.total_paise ?? null)
  const payoff = useBookPayoff(session.id, state.ts, book, left, tab === 'payoff' || tab === 'greeks')
  const greeks = () => {
    if (!payoff.placed || book === null) {
      return <p className={styles.note}>{NOTHING_PLACED}</p>
    }
    if (!payoff.included) {
      return <p className={styles.note}>{NOTHING_INCLUDED}</p>
    }
    const read = payoff.read.data
    return read === undefined ? (
      <p role="status" className={styles.note}>
        Reading the payoff…
      </p>
    ) : (
      <GreeksTab underlying={session.underlying} payoff={read} timesLot={timesLot} onTimesLot={setTimesLot} />
    )
  }
  return (
    <section className={`${layout.panel} ${layout.analysisPanel}`} aria-label="Payoff and analysis">
      <Tabs label="The analysis" className={layout.filling} tabs={RIGHT_TABS} chosen={tab} onChoose={setTab}>
        {tab === 'payoff' && <PayoffTab id={session.id} state={state} payoff={payoff} timesLot={timesLot} onTimesLot={setTimesLot} />}
        {tab === 'legs' && <LegsTab id={session.id} underlying={session.underlying} book={book} spot={state.spot_paise ?? null} candles={session.source === 'candles'} />}
        {tab === 'greeks' && greeks()}
        {tab === 'charts' && <ChartsTab session={session} state={state} line={line} />}
        {tab === 'alerts' && <AlertsTab id={session.id} underlying={session.underlying} alerts={alerts} />}
        {tab === 'activity' && <ActivityTab book={book} alerts={alerts} underlying={session.underlying} />}
      </Tabs>
    </section>
  )
}

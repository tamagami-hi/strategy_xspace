import { useSearch } from '@tanstack/react-router'
import { useId, useState } from 'react'
import { useMarketStatus } from '../../api/queries/session'
import { ReplayViewer } from '../../replay/ReplayViewer'
import { DayBar } from '../../replay/DayBar'
import { isMarketOpen, useReplaySession } from '../../replay/useReplaySession'
import { closeText } from '../../replay/useStrategyChoice'
import components from '../../styles/components.module.css'
import styles from '../../styles/replay.module.css'
import { Problems } from '../admin/Problems'
import { PageHeader } from '../shell/PageHeader'

function OpenProblem({ error }: { error: Error | null }) {
  const market = useMarketStatus(true)
  if (!isMarketOpen(error)) {
    return <Problems error={error} />
  }
  const closes = market.data?.work_held ? market.data.closes_ts : null
  return (
    <p role="alert" className={styles.problem}>
      The market is open, so a strategy cannot be attached until {closeText(closes)}. The day can still be watched
      without one.
    </p>
  )
}

export function ReplayPage() {
  const search = useSearch({ from: '/signed/replay' })
  const replay = useReplaySession()
  const { session } = replay
  const watched = session?.id ?? null
  const [choosing, setChoosing] = useState(watched === null)
  const [choseFor, setChoseFor] = useState(watched)
  const form = useId()
  if (choseFor !== watched) {
    setChoseFor(watched)
    setChoosing(watched === null)
  }
  return (
    <section className={styles.page} aria-label="Replay" data-watching={session !== null}>
      {session ? (
        <h1 className={components.visuallyHidden}>Replay</h1>
      ) : (
        <PageHeader title="Replay" meta={<span>One day, watched second by second</span>} />
      )}
      <DayBar search={search} busy={replay.busy} session={session} note={session ? null : replay.note} open={choosing} form={form} onOpen={replay.open} />
      <OpenProblem error={replay.problem} />
      {session && (
        <ReplayViewer key={session.id} session={session} choosing={choosing} form={form} onChoosing={() => setChoosing(!choosing)} />
      )}
    </section>
  )
}

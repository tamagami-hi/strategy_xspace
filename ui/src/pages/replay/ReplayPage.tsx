import { useSearch } from '@tanstack/react-router'
import { useMarketStatus } from '../../api/queries/session'
import { ReplayViewer } from '../../replay/ReplayViewer'
import { OpenForm } from '../../replay/OpenForm'
import { isMarketOpen, useReplaySession } from '../../replay/useReplaySession'
import { closeText } from '../../replay/useStrategyChoice'
import styles from '../../styles/replay.module.css'
import { Problems } from '../admin/Problems'
import { PageHeader } from '../shell/PageHeader'

function OpenProblem({ error }: { error: Error | null }) {
  const market = useMarketStatus(true)
  if (!isMarketOpen(error)) {
    return <Problems error={error} />
  }
  const closes = market.data?.session_open ? market.data.closes_ts : null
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
  return (
    <section className={styles.page} aria-label="Replay">
      <PageHeader title="Replay" meta={<span>One day, watched second by second</span>} />
      <OpenForm search={search} busy={replay.busy} onOpen={replay.open} />
      {replay.note && (
        <p role="status" className={styles.note}>
          {replay.note}
        </p>
      )}
      <OpenProblem error={replay.problem} />
      {replay.session && <ReplayViewer key={replay.session.id} session={replay.session} />}
    </section>
  )
}

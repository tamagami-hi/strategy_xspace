import { useNavigate, useParams } from '@tanstack/react-router'
import { useState } from 'react'
import { isGone } from '../../api/gone'
import { isFirstRead } from '../../api/queries/firstRead'
import { type Access, useAccess, useAdjustments, useRun } from '../../api/queries/results'
import type { RunDetail } from '../../api/types'
import { Dialog } from '../../components/Dialog'
import { Gone } from '../../components/Gone'
import { Menu } from '../../components/Menu'
import { MoreIcon } from '../../components/icons'
import { PendingHeader } from '../../components/PendingHeader'
import { ReadAgain } from '../../components/ReadAgain'
import { Reserved } from '../../components/Reserved'
import { partOf } from '../../format/counts'
import { ReadOnlyLine } from '../../results/ReadOnlyLine'
import { RunView, type RunViewState, ViewActions, useRunView } from '../../results/RunView'
import { SharePanel } from '../../results/SharePanel'
import styles from '../../styles/results.module.css'
import { PageHeader } from '../shell/PageHeader'
import { RemoveRun } from './RemoveRun'

function OwnerActions({ detail }: { detail: RunDetail }) {
  const [asked, setAsked] = useState<'share' | 'remove' | null>(null)
  const navigate = useNavigate()
  return (
    <>
      <button type="button" data-variant="primary" aria-haspopup="dialog" onClick={() => setAsked('share')}>
        Share
      </button>
      <Menu
        label="More actions"
        button={<MoreIcon />}
        items={[{ label: 'Remove this run', danger: true, onSelect: () => setAsked('remove') }]}
      />
      <Dialog title="Share the run" open={asked === 'share'} onClose={() => setAsked(null)}>
        <SharePanel run={detail.id} />
      </Dialog>
      {asked === 'remove' && (
        <RemoveRun run={detail} onClose={() => setAsked(null)} onRemoved={() => navigate({ to: '/runs' })} />
      )}
    </>
  )
}

function Header({ detail, access, state }: { detail: RunDetail; access: Access; state: RunViewState | null }) {
  return (
    <PageHeader
      title={detail.name}
      meta={
        <>
          <ReadOnlyLine
            sharedBy={access === 'grantee' ? detail.shared_by : null}
            owner={access === 'admin' ? detail.owner.username : null}
          />
          <span className={styles.fact}>
            {detail.strategy.name}, version {detail.strategy.version}
          </span>
          <span className={styles.fact}>
            {detail.date_from} to {detail.date_to}
          </span>
        </>
      }
      actions={
        <>
          {state && <ViewActions state={state} />}
          {(access === 'owner' || access === 'checking') && (
            <Reserved until={access === 'checking'}>
              <OwnerActions detail={detail} />
            </Reserved>
          )}
        </>
      }
    />
  )
}

function Done({ detail, access }: { detail: RunDetail; access: Access }) {
  const state = useRunView(detail, access)
  return (
    <>
      <Header detail={detail} access={access} state={state} />
      <RunView state={state} />
    </>
  )
}

function Result({ detail }: { detail: RunDetail }) {
  const access = useAccess(detail)
  const adjustments = useAdjustments(detail.id, detail.status === 'done')
  if (isFirstRead(adjustments)) {
    return <PendingHeader title="Reading the run…" meta actions />
  }
  return (
    <section className={styles.page} aria-label="Run result">
      {detail.status === 'done' ? (
        <Done detail={detail} access={access} />
      ) : (
        <>
          <Header detail={detail} access={access} state={null} />
          <p role="status">
            The run is {detail.status}
            {detail.days_total ? `: ${partOf(detail.days_done ?? 0, detail.days_total, 'days')}` : ''}
            {detail.error ? `: ${detail.error}` : ''}
          </p>
        </>
      )}
    </section>
  )
}

export function RunResultPage() {
  const { id } = useParams({ from: '/signed/runs/$id' })
  const run = useRun(id)
  if (run.isPending) {
    return <PendingHeader title="Reading the run…" meta actions />
  }
  if (isGone(run.error)) {
    return <Gone what="run" />
  }
  if (run.data === undefined) {
    return (
      <p role="alert" className={styles.problem}>
        {run.error.message}
      </p>
    )
  }
  return (
    <>
      <ReadAgain what="The run" query={run} />
      <Result detail={run.data} />
    </>
  )
}

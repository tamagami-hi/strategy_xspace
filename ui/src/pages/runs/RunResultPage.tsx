import { useParams, useRouterState } from '@tanstack/react-router'
import { useState } from 'react'
import { type Access, useAccess, useRun } from '../../api/queries/results'
import type { RunDetail } from '../../api/types'
import { Dialog } from '../../components/Dialog'
import { Menu } from '../../components/Menu'
import { MoreIcon } from '../../components/icons'
import { partOf } from '../../format/counts'
import { RunView, type RunViewState, ViewActions, useRunView } from '../../results/RunView'
import { SharePanel } from '../../results/SharePanel'
import styles from '../../styles/results.module.css'
import { PageHeader } from '../shell/PageHeader'
import { adminNote } from '../shell/readOnly'
import { DeleteRun } from './DeleteRun'

function whoseText(access: Access, sharedBy: string | null, owner: string | undefined) {
  if (access === 'grantee') {
    return `Shared with you by ${sharedBy}: read-only`
  }
  return access === 'admin' ? adminNote(owner, 'run') : null
}

function OwnerActions({ detail }: { detail: RunDetail }) {
  const [asked, setAsked] = useState<'share' | 'delete' | null>(null)
  return (
    <>
      <button type="button" aria-haspopup="dialog" onClick={() => setAsked('share')}>
        Share
      </button>
      <Menu
        label="More actions"
        button={<MoreIcon />}
        items={[{ label: 'Delete this run', danger: true, onSelect: () => setAsked('delete') }]}
      />
      <Dialog title="Share the run" open={asked === 'share'} onClose={() => setAsked(null)}>
        <SharePanel run={detail.id} />
      </Dialog>
      <DeleteRun detail={detail} open={asked === 'delete'} onClose={() => setAsked(null)} />
    </>
  )
}

function Header({ detail, access, state }: { detail: RunDetail; access: Access; state: RunViewState | null }) {
  const owner = useRouterState({ select: (state) => state.location.state.owner })
  const whose = whoseText(access, detail.shared_by, owner)
  return (
    <PageHeader
      title={detail.name}
      meta={
        <>
          <span>
            {detail.strategy.name}, version {detail.strategy.version}
          </span>
          <span>
            {detail.date_from} to {detail.date_to}
          </span>
          {whose && <span className={styles.whose}>{whose}</span>}
        </>
      }
      actions={
        <>
          {state && <ViewActions state={state} />}
          {access === 'owner' && <OwnerActions detail={detail} />}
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
    return <p className={styles.note}>Reading the run…</p>
  }
  if (run.isError) {
    return (
      <p role="alert" className={styles.problem}>
        {run.error.message}
      </p>
    )
  }
  return <Result detail={run.data} />
}

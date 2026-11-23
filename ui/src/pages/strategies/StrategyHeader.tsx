import { Link, useNavigate } from '@tanstack/react-router'
import { useState } from 'react'
import { useChangeStrategy, useDeleteStrategy } from '../../api/queries/strategies'
import type { StrategyFull } from '../../api/types/strategies'
import { Refusal } from '../../builder/DocumentParts'
import { Dialog } from '../../components/Dialog'
import { Reserved } from '../../components/Reserved'
import { MoreIcon } from '../../components/icons'
import { Menu } from '../../components/Menu'
import { istDateTime } from '../../format/time'
import { ReadOnlyLine } from '../../results/ReadOnlyLine'
import styles from '../../styles/strategies.module.css'
import { PageHeader } from '../shell/PageHeader'

function VersionPicker({ detail, shown }: { detail: StrategyFull; shown: number }) {
  const navigate = useNavigate()
  return (
    <label className={styles.versionPicker}>
      <span>Version shown</span>
      <select
        value={shown}
        onChange={(event) =>
          navigate({ to: '/strategies/$id/v/$version', params: { id: detail.id, version: event.target.value } })
        }
      >
        {detail.versions.map(({ version, created_ts: created }) => (
          <option key={version} value={version}>
            {`Version ${version}${version === detail.latest_version ? ', the latest' : ''}, ${istDateTime(created)}`}
          </option>
        ))}
      </select>
    </label>
  )
}

function DeleteDialog({ detail, open, onClose }: { detail: StrategyFull; open: boolean; onClose: () => void }) {
  const remove = useDeleteStrategy(detail.id)
  const navigate = useNavigate()
  const close = () => {
    remove.reset()
    onClose()
  }
  return (
    <Dialog
      title={`Delete ${detail.name} for good?`}
      open={open}
      onClose={close}
      alert
      actions={
        <>
          <button type="button" onClick={close}>
            Keep it
          </button>
          <button
            type="button"
            data-variant="danger"
            disabled={remove.isPending}
            onClick={() => remove.mutate(undefined, { onSuccess: () => navigate({ to: '/strategies' }) })}
          >
            Yes, delete
          </button>
        </>
      }
    >
      <p>Its versions go with it. A strategy a run cites cannot be deleted: archive it instead.</p>
      <Refusal error={remove.error} />
    </Dialog>
  )
}

function OwnerActions({ detail }: { detail: StrategyFull }) {
  const change = useChangeStrategy(detail.id)
  const [deleting, setDeleting] = useState(false)
  return (
    <>
      <Menu
        label="More actions"
        button={<MoreIcon />}
        items={[
          {
            label: detail.archived ? 'Bring back' : 'Archive',
            disabled: change.isPending,
            onSelect: () => change.mutate({ archived: !detail.archived }),
          },
          { label: 'Delete', danger: true, onSelect: () => setDeleting(true) },
        ]}
      />
      <DeleteDialog detail={detail} open={deleting} onClose={() => setDeleting(false)} />
      <Refusal error={change.error} />
    </>
  )
}

function Meta({ detail, readOnly }: { detail: StrategyFull; readOnly: boolean }) {
  return (
    <>
      <ReadOnlyLine owner={readOnly ? detail.owner_username : null} />
      {detail.description && <span>{detail.description}</span>}
      {detail.archived && <span>Archived</span>}
      {detail.copied_from && (
        <span>
          A copy of version {detail.copied_from.version} from {detail.copied_from.owner_username ?? 'an account now gone'}
        </span>
      )}
    </>
  )
}

export function StrategyHeader({
  detail,
  shown,
  owner,
  checking,
}: {
  detail: StrategyFull
  shown: number
  owner: boolean
  checking: boolean
}) {
  const search = { strategy: detail.id, version: shown }
  return (
    <PageHeader
      title={detail.name}
      meta={<Meta detail={detail} readOnly={!owner && !checking} />}
      actions={
        <>
          <VersionPicker detail={detail} shown={shown} />
          {(owner || checking) && (
            <Reserved until={checking}>
              <Link to="/runs/new" search={search} data-variant="primary">
                Set up a run
              </Link>
              <Link to="/sweeps/new" search={search} data-variant="secondary">
                Set up a sweep
              </Link>
              <OwnerActions detail={detail} />
            </Reserved>
          )}
        </>
      }
    />
  )
}

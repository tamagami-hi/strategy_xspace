import { useQueryClient } from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import { useState } from 'react'
import { runListKey } from '../../api/queries/runs'
import { useChangeStrategy } from '../../api/queries/strategies'
import type { StrategyFull } from '../../api/types/strategies'
import { Refusal } from '../../builder/DocumentParts'
import { Reserved } from '../../components/Reserved'
import { MoreIcon } from '../../components/icons'
import { Menu } from '../../components/Menu'
import { RemoveButton } from '../../components/RemoveButton'
import { istDateTime } from '../../format/time'
import { ReadOnlyLine } from '../../results/ReadOnlyLine'
import styles from '../../styles/strategies.module.css'
import { PageHeader } from '../shell/PageHeader'
import { RemoveStrategy, type StrategyCounts } from './RemoveStrategy'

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

function useReadCounts(detail: StrategyFull): StrategyCounts {
  const client = useQueryClient()
  const read = (key: string[]) => client.getQueryData<unknown[]>([...key, 'strategy', detail.id])?.length
  return { versions: detail.versions.length, runs: read(runListKey), sweeps: read(['sweeps']) }
}

function Remove({ detail, onClose }: { detail: StrategyFull; onClose: () => void }) {
  const navigate = useNavigate()
  const counts = useReadCounts(detail)
  return (
    <RemoveStrategy
      id={detail.id}
      name={detail.name}
      counts={counts}
      onClose={onClose}
      onRemoved={() => navigate({ to: '/strategies' })}
    />
  )
}

function OwnerActions({ detail }: { detail: StrategyFull }) {
  const change = useChangeStrategy(detail.id)
  const [removing, setRemoving] = useState(false)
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
        ]}
      />
      <RemoveButton name="this strategy" onAsk={() => setRemoving(true)} />
      {removing && <Remove detail={detail} onClose={() => setRemoving(false)} />}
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

import { Link, useNavigate } from '@tanstack/react-router'
import { useRef, useState } from 'react'
import { useStrategies } from '../../api/queries/strategies'
import type { StrategyRow } from '../../api/types/strategies'
import { Menu } from '../../components/Menu'
import { ReadFailure } from '../../components/ReadFailure'
import { RemoveButton } from '../../components/RemoveButton'
import { MoreIcon } from '../../components/icons'
import { useRoomBelow } from '../../components/useRoomBelow'
import builder from '../../styles/builder.module.css'
import styles from '../../styles/strategies.module.css'
import { useKept } from '../shell/kept'
import { PageHeader } from '../shell/PageHeader'
import { RemoveStrategy } from './RemoveStrategy'

function counted(rows: number) {
  return rows === 1 ? '1 strategy' : `${rows} strategies`
}

function RowActions({ row }: { row: StrategyRow }) {
  const navigate = useNavigate()
  return (
    <Menu
      label={`Actions for ${row.name}`}
      button={<MoreIcon />}
      items={[
        {
          label: 'Open the strategy',
          onSelect: () => void navigate({ to: '/strategies/$id', params: { id: row.id } }),
        },
        {
          label: 'Set up a sweep',
          onSelect: () =>
            void navigate({ to: '/sweeps/new', search: { strategy: row.id, version: row.latest_version } }),
        },
      ]}
    />
  )
}

function Row({ row, onRemove }: { row: StrategyRow; onRemove: () => void }) {
  return (
    <tr>
      <td>
        <span className={styles.name}>
          <Link to="/strategies/$id" params={{ id: row.id }}>
            {row.name}
          </Link>
          {row.archived && <small className={styles.tag}>archived</small>}
          {row.copied_from && (
            <small className={styles.tag}>from {row.copied_from.owner_username ?? 'an account now gone'}</small>
          )}
        </span>
      </td>
      <td>{row.underlyings.join(', ')}</td>
      <td className={styles.figure}>{row.latest_version}</td>
      <td className={styles.figure}>{row.runs}</td>
      <td className={styles.go}>
        <Link to="/runs/new" search={{ strategy: row.id, version: row.latest_version }}>
          Set up a run of {row.name}
        </Link>
        <RemoveButton row name={row.name} onAsk={onRemove} />
        <RowActions row={row} />
      </td>
    </tr>
  )
}

export function StrategyListPage() {
  const [archived, setArchived] = useKept('list:strategies:archived', false)
  const [removing, setRemoving] = useState<StrategyRow | null>(null)
  const strategies = useStrategies(archived)
  const rows = strategies.data?.items ?? []
  const scroller = useRef<HTMLDivElement>(null)
  useRoomBelow(scroller, true)
  return (
    <section className={builder.page} aria-label="Strategies">
      <PageHeader
        title="Strategies"
        actions={
          <Link to="/strategies/new" data-variant="primary">
            New strategy
          </Link>
        }
      />
      <ReadFailure what="The strategies" query={strategies} />
      <div className={styles.listPanel}>
        <div className={styles.listHead}>
          <p className={styles.note}>{strategies.data ? counted(rows.length) : 'Reading the strategies…'}</p>
          <label>
            <input type="checkbox" checked={archived} onChange={(event) => setArchived(event.target.checked)} />
            Show archived
          </label>
        </div>
        <div ref={scroller} className={styles.scroll}>
          <table className={styles.table} aria-label="Strategies">
            <thead>
              <tr>
                <th>Name</th>
                <th>Underlying</th>
                <th className={styles.figure}>Latest version</th>
                <th className={styles.figure}>Runs</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => (
                <Row key={row.id} row={row} onRemove={() => setRemoving(row)} />
              ))}
            </tbody>
          </table>
        </div>
        {strategies.data && rows.length === 0 && (
          <p className={styles.empty}>No strategy yet: New strategy builds the first.</p>
        )}
      </div>
      {removing && (
        <RemoveStrategy
          id={removing.id}
          name={removing.name}
          counts={{ versions: removing.latest_version, runs: removing.runs }}
          onClose={() => setRemoving(null)}
          onRemoved={() => setRemoving(null)}
        />
      )}
    </section>
  )
}

import { Link } from '@tanstack/react-router'
import { useStopShare } from '../../api/queries/sharing'
import type { Given } from '../../api/types/sharing'
import { istDateTime } from '../../format/time'
import styles from '../../styles/admin.module.css'
import shareStyles from '../../styles/share.module.css'
import { useConfirm } from '../admin/Confirm'
import { Problems } from '../admin/Problems'
import { WideTable } from '../admin/WideTable'

function kindOf(row: Given) {
  if (row.kind === 'run') {
    return 'Run, read-only'
  }
  const source = row.source?.name ?? 'a strategy since removed'
  return `Copy of ${source}, version ${row.source?.version ?? 'unknown'}`
}

function What({ row, admin }: { row: Given; admin: boolean }) {
  if (row.kind === 'run') {
    return (
      <Link to="/runs/$id" params={{ id: row.subject.id }}>
        {row.subject.name}
      </Link>
    )
  }
  if (admin) {
    return (
      <Link to="/strategies/$id" params={{ id: row.subject.id }}>
        {row.subject.name}
      </Link>
    )
  }
  return <>{row.subject.name}</>
}

function question(row: Given, admin: boolean, me: string) {
  const { owner, receiver, subject } = row
  if (!admin || owner.username === me) {
    return `Stop sharing ${subject.name} with ${receiver.username}: they are told.`
  }
  return `Stop sharing ${owner.username}'s run ${subject.name} with ${receiver.username}: both are told.`
}

export function GivenTable({
  label,
  rows,
  admin,
  me,
  empty,
}: {
  label: string
  rows: readonly Given[]
  admin: boolean
  me: string
  empty: string
}) {
  const stop = useStopShare(admin)
  const { ask, question: asked } = useConfirm()
  function stopping(row: Given) {
    ask(question(row, admin, me), () => stop.mutate({ run: row.subject.id, receiver: row.receiver.id }))
  }
  return (
    <>
      <WideTable label={label}>
        <thead>
          <tr>
            <th>What</th>
            <th>Kind</th>
            {admin && <th>Owner</th>}
            <th>With</th>
            <th>When</th>
            <th>Stop</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={`${row.kind}:${row.subject.id}:${row.receiver.id}`}>
              <td>
                <What row={row} admin={admin} />
              </td>
              <td className={styles.prose}>{kindOf(row)}</td>
              {admin && <td className={shareStyles.name}>{row.owner.username}</td>}
              <td className={shareStyles.name}>{row.receiver.username}</td>
              <td className={shareStyles.name}>{istDateTime(row.created_ts)}</td>
              <td>
                {row.kind === 'run' && (
                  <button
                    type="button"
                    aria-label={`Stop sharing ${row.subject.name} with ${row.receiver.username}`}
                    onClick={() => stopping(row)}
                  >
                    Stop sharing
                  </button>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </WideTable>
      {rows.length === 0 && <p className={styles.note}>{empty}</p>}
      <Problems error={stop.error} />
      {asked}
    </>
  )
}

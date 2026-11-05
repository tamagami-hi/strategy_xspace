import { Link } from '@tanstack/react-router'
import { type FormEvent, useState } from 'react'
import { rowsOf, settingsKey, usePages, useSend } from '../../api/queries/admin'
import type { SettingRow } from '../../api/types/admin'
import { istDateTime } from '../../format/time'
import styles from '../../styles/admin.module.css'
import { useConfirm } from './Confirm'
import { bytesText } from './format'
import { Problems } from './Problems'
import { WideTable } from './WideTable'

const SETTINGS = '/api/v1/admin/settings'
const BUDGET = 'cache_budget_gib'
const QUOTA = 'default_user_quota_bytes'
const WHOLE = '[0-9]{1,15}'
const MEANINGS: Record<string, string> = {
  [BUDGET]: "The replay store's budget, in GiB",
  [QUOTA]: 'Storage of a user with no quota of their own, in bytes; empty means no quota',
  max_analysis_jobs: 'Analysis jobs at once, all users',
  max_builder_jobs: 'Builder runs at once, all users',
  max_jobs_per_user: 'Running jobs per user; the rest queue',
  max_queued_jobs_per_user: 'Jobs a user may have queued at once',
  max_replays_per_user: 'Live replay sessions per user',
  max_trials_per_sweep: 'Trials in one sweep or walk-forward',
}

function valueText(key: string, value: number | null) {
  if (key === QUOTA) {
    return value === null ? 'no quota' : bytesText(value)
  }
  return value === null ? 'unset' : String(value)
}

function changedText(row: SettingRow) {
  if (row.updated_by === null || row.updated_ts === null) {
    return ''
  }
  return `${row.updated_by.username}, ${istDateTime(row.updated_ts)}`
}

function ChangeForm({ row, onChange }: { row: SettingRow; onChange: (value: number | null) => void }) {
  const [typed, setTyped] = useState(row.value === null ? '' : String(row.value))
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const text = typed.trim()
    onChange(text === '' ? null : Number(text))
  }
  return (
    <form className={styles.tools} onSubmit={submit} aria-label={`Change ${row.key}`}>
      <label>
        {row.key}
        <input
          inputMode="numeric"
          pattern={WHOLE}
          required={row.key !== QUOTA}
          value={typed}
          onChange={(event) => setTyped(event.target.value)}
        />
      </label>
      <button type="submit" aria-label={`Change ${row.key}`}>
        Change
      </button>
    </form>
  )
}

export function AdminSettingsPage() {
  const pages = usePages<SettingRow>(settingsKey, `${SETTINGS}?limit=50`)
  const { ask, question } = useConfirm()
  const change = useSend<{ key: string; value: number | null }, SettingRow>(
    'PUT',
    ({ key }) => `${SETTINGS}/${key}`,
    ({ value }) => ({ value }),
    [settingsKey],
  )
  function asked(row: SettingRow, value: number | null) {
    ask(`Change ${row.key} from ${valueText(row.key, row.value)} to ${valueText(row.key, value)}.`, () =>
      change.mutate({ key: row.key, value }),
    )
  }
  return (
    <section className={styles.page} aria-label="Settings">
      <h2>Settings</h2>
      <Problems error={pages.error ?? change.error} />
      <WideTable>
        <thead>
          <tr>
            <th>Meaning</th>
            <th>Now</th>
            <th>Change</th>
            <th>Last changed</th>
          </tr>
        </thead>
        <tbody>
          {rowsOf(pages.data).map((row) => (
            <tr key={row.key}>
              <td>{MEANINGS[row.key] ?? row.key}</td>
              <td>{valueText(row.key, row.value)}</td>
              <td>
                {row.key === BUDGET ? (
                  <Link to="/admin/storage">Change it on the storage page</Link>
                ) : (
                  <ChangeForm key={String(row.value)} row={row} onChange={(value) => asked(row, value)} />
                )}
              </td>
              <td>{changedText(row)}</td>
            </tr>
          ))}
        </tbody>
      </WideTable>
      {question}
    </section>
  )
}

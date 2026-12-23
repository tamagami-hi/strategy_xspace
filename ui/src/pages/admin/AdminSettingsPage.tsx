import { Link } from '@tanstack/react-router'
import { type FormEvent, useState } from 'react'
import { rowsOf, settingsKey, usePages, useSend } from '../../api/queries/admin'
import type { SettingRow } from '../../api/types/admin'
import { istDateTime } from '../../format/time'
import styles from '../../styles/admin.module.css'
import { useConfirm } from './Confirm'
import { bytesText } from './format'
import { Panel } from './Panel'
import { Problems } from './Problems'
import { WideTable } from './WideTable'

const SETTINGS = '/api/v1/admin/settings'
const BUDGET = 'cache_budget_gib'
const QUOTA = 'default_user_quota_bytes'
const HOLD = 'market_hours_hold'
const ROOM = 'job_room'
const BUILDER_MEMORY = 'builder_job_memory_mib'
const PROFILE = new Set([ROOM, BUILDER_MEMORY])
const COUNTED_BY_ROOM = new Set(['max_builder_jobs', 'max_jobs_per_user'])
const CANDLE_THREADS = 'sweep_threads_candles'
const SECONDS_THREADS = 'sweep_threads_seconds'
const MCP_ON = 'mcp_enabled'
const MCP_MOST = 'mcp_max_clients'
const NULLABLE = new Set([QUOTA, CANDLE_THREADS, SECONDS_THREADS, MCP_MOST])
const WHOLE = '[0-9]{1,15}'
const MEANINGS: Record<string, string> = {
  [BUDGET]: "The replay store's budget, in GiB",
  [QUOTA]: 'Storage of a user with no quota of their own, in bytes; empty means no quota',
  [ROOM]:
    "Builder jobs start by free room, judged at each claim from the test app's memory and cores and the box's memory (the test stack's profile, DEP-20); on, the builder and per-user counts are not used",
  [BUILDER_MEMORY]:
    "A builder job's memory budget in MiB, kept free for each builder job that runs (the test stack's profile); unset, no builder job starts while jobs start by free room",
  [HOLD]:
    "The market-hours hold: on, runs, sweeps, analyses, replays with a strategy and store builds wait for the close while either exchange's F&O session is open; off, they run through it",
  max_analysis_jobs: 'Analysis jobs at once, all users',
  max_builder_jobs: 'Builder runs at once, all users',
  max_jobs_per_user: 'Running jobs per user; the rest queue',
  max_queued_jobs_per_user: 'Jobs a user may have queued at once',
  max_replays_per_user: 'Live replay sessions per user',
  max_trials_per_sweep: 'Trials in one sweep or walk-forward',
  [CANDLE_THREADS]:
    "Threads a sweep or walk-forward on candles (or hybrid) runs its trials on, each thread a trial at a time; at most the app's cores; empty means one",
  [SECONDS_THREADS]:
    "Threads a per-second sweep or walk-forward steps its trials on, each day read once; at most the app's cores; empty means two",
  [MCP_ON]: 'Whether Claude may connect at all; off, every connection is refused',
  [MCP_MOST]: 'Claude connections live at once; empty means no limit',
}

type Value = SettingRow['value']

function valueText(key: string, value: Value, byRoom = false) {
  if (key === HOLD || key === ROOM || key === MCP_ON) {
    return value === true ? 'on' : 'off'
  }
  if (key === BUILDER_MEMORY && typeof value === 'number') {
    return `${value} MiB`
  }
  if (byRoom && COUNTED_BY_ROOM.has(key) && value !== null) {
    return `${value}, not used: builder jobs start by free room`
  }
  if (key === QUOTA) {
    return typeof value === 'number' ? bytesText(value) : 'no quota'
  }
  return value === null ? 'unset' : String(value)
}

function changedText(row: SettingRow) {
  if (row.updated_by === null || row.updated_ts === null) {
    return ''
  }
  return `${row.updated_by.username}, ${istDateTime(row.updated_ts)}`
}

function HoldSwitch({ row, onChange }: { row: SettingRow; onChange: (value: boolean) => void }) {
  const on = row.value === true
  return (
    <button type="button" onClick={() => onChange(!on)}>
      {on ? 'Turn the hold off' : 'Turn the hold on'}
    </button>
  )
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
          required={!NULLABLE.has(row.key)}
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
  const change = useSend<{ key: string; value: Value }, SettingRow>(
    'PUT',
    ({ key }) => `${SETTINGS}/${key}`,
    ({ value }) => ({ value }),
    [settingsKey],
  )
  function asked(row: SettingRow, value: Value) {
    ask(`Change ${row.key} from ${valueText(row.key, row.value)} to ${valueText(row.key, value)}.`, () =>
      change.mutate({ key: row.key, value }),
    )
  }
  const rows = rowsOf(pages.data)
  const byRoom = rows.some((row) => row.key === ROOM && row.value === true)
  return (
    <section className={styles.page} aria-label="Settings">
      <Problems error={pages.error ?? change.error} />
      <Panel title="Settings">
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
            {rows.map((row) => (
              <tr key={row.key}>
                <td className={styles.prose}>{MEANINGS[row.key] ?? row.key}</td>
                <td>{valueText(row.key, row.value, byRoom)}</td>
                <td>
                  {row.key === BUDGET && <Link to="/admin/storage">Change it on the storage page</Link>}
                  {row.key === MCP_ON && <Link to="/admin/claude">Change it on the Claude connections page</Link>}
                  {row.key === HOLD && <HoldSwitch row={row} onChange={(value) => asked(row, value)} />}
                  {PROFILE.has(row.key) && "Written by the test stack's profile"}
                  {row.key !== BUDGET && row.key !== HOLD && row.key !== MCP_ON && !PROFILE.has(row.key) && (
                    <ChangeForm key={String(row.value)} row={row} onChange={(value) => asked(row, value)} />
                  )}
                </td>
                <td>{changedText(row)}</td>
              </tr>
            ))}
          </tbody>
        </WideTable>
      </Panel>
      {question}
    </section>
  )
}

import { type FormEvent, useState } from 'react'
import { marketKey, useSend } from '../../api/queries/admin'
import type { Withdrawal, WithdrawalListed, WithdrawnDay } from '../../api/types/admin'
import { counted } from '../../format/counts'
import styles from '../../styles/admin.module.css'
import { useConfirm } from './Confirm'
import { Problems } from './Problems'
import { WideTable } from './WideTable'

const EVERY_SOURCE = ''

interface Draft {
  from: string
  to: string
  source: string
  reason: string
}

function withdrawalOf(draft: Draft): Withdrawal {
  const asked = { from: draft.from, to: draft.to, reason: draft.reason }
  return draft.source === EVERY_SOURCE ? asked : { ...asked, source: draft.source }
}

function Listed({ days, problem }: { days: WithdrawnDay[] | null; problem: string | null }) {
  if (days === null) {
    return (
      <p role="alert" className={styles.problem}>
        The withdrawn list cannot be read: {problem}
      </p>
    )
  }
  if (days.length === 0) {
    return <p>No source-day is withdrawn</p>
  }
  return (
    <WideTable>
      <thead>
        <tr>
          <th>Date</th>
          <th>Source</th>
          <th>Reason</th>
        </tr>
      </thead>
      <tbody>
        {days.map((day) => (
          <tr key={`${day.date} ${day.source}`}>
            <td>{day.date}</td>
            <td>{day.source}</td>
            <td>{day.reason}</td>
          </tr>
        ))}
      </tbody>
    </WideTable>
  )
}

interface Props {
  days: WithdrawnDay[] | null
  problem: string | null
  sources: string[]
}

export function WithdrawnDays({ days, problem, sources }: Props) {
  const { ask, question } = useConfirm()
  const withdraw = useSend<Withdrawal, WithdrawalListed>(
    'POST',
    () => '/api/v1/admin/market/withdrawn',
    (input) => input,
    [marketKey],
  )
  const [draft, setDraft] = useState<Draft>({ from: '', to: '', source: EVERY_SOURCE, reason: '' })
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const named = draft.source === EVERY_SOURCE ? 'every source' : draft.source
    ask(
      `List the registered source-days of ${named} from ${draft.from} to ${draft.to} as withdrawn: the rebuild check takes their records as given and checks every other day against the archive. The list keeps them; this page cannot remove one.`,
      () => withdraw.mutate(withdrawalOf(draft)),
    )
  }
  return (
    <fieldset className={styles.panel}>
      <legend>Withdrawn source-days</legend>
      <Listed days={days} problem={problem} />
      <form className={styles.tools} onSubmit={submit} aria-label="List source-days as withdrawn">
        <label>
          From
          <input type="date" required value={draft.from} onChange={(event) => setDraft({ ...draft, from: event.target.value })} />
        </label>
        <label>
          To
          <input type="date" required value={draft.to} onChange={(event) => setDraft({ ...draft, to: event.target.value })} />
        </label>
        <label>
          Source
          <select value={draft.source} onChange={(event) => setDraft({ ...draft, source: event.target.value })}>
            <option value={EVERY_SOURCE}>Every source</option>
            {sources.map((source) => (
              <option key={source} value={source}>
                {source}
              </option>
            ))}
          </select>
        </label>
        <label>
          Reason
          <input
            type="text"
            required
            maxLength={500}
            value={draft.reason}
            onChange={(event) => setDraft({ ...draft, reason: event.target.value })}
          />
        </label>
        <button type="submit" disabled={withdraw.isPending}>
          List as withdrawn
        </button>
      </form>
      <Problems error={withdraw.error} />
      {withdraw.isSuccess && <p role="status">{counted(withdraw.data.listed, 'source-days')} listed as withdrawn</p>}
      {question}
    </fieldset>
  )
}

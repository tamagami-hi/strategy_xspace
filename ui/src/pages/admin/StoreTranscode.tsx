import { type FormEvent, useState } from 'react'
import { adminJobsKey, storageKey, useSend } from '../../api/queries/admin'
import type { TranscodeQueued, TranscodeRange } from '../../api/types/admin'
import { counted } from '../../format/counts'
import styles from '../../styles/admin.module.css'
import { useConfirm } from './Confirm'
import { Problems } from './Problems'

export function StoreTranscode({ configured }: { configured: boolean }) {
  const { ask, question } = useConfirm()
  const transcode = useSend<TranscodeRange, TranscodeQueued>(
    'POST',
    () => '/api/v1/admin/store/transcode',
    (input) => input,
    [storageKey, adminJobsKey],
  )
  const [range, setRange] = useState<TranscodeRange>({ from: '', to: '' })
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    ask(
      `Transcode every archived day from ${range.from} to ${range.to} into the store, skipping a day already stored. It is a job, held while the session is open.`,
      () => transcode.mutate(range),
    )
  }
  return (
    <fieldset className={styles.panel}>
      <legend>Transcode</legend>
      <form className={styles.tools} onSubmit={submit} aria-label="Transcode a range">
        <label>
          From
          <input
            type="date"
            required
            value={range.from}
            onChange={(event) => setRange({ ...range, from: event.target.value })}
          />
        </label>
        <label>
          To
          <input
            type="date"
            required
            value={range.to}
            onChange={(event) => setRange({ ...range, to: event.target.value })}
          />
        </label>
        <button type="submit" disabled={!configured || transcode.isPending}>
          Transcode the days
        </button>
      </form>
      {!configured && <p className={styles.note}>A transcode needs a configured store.</p>}
      <Problems error={transcode.error} />
      {transcode.isSuccess && (
        <p role="status">The transcode of {counted(transcode.data.days, 'days')} is queued; it waits if the session is open</p>
      )}
      {question}
    </fieldset>
  )
}

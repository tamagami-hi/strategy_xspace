import type { FormEvent } from 'react'
import type { StockSplitRow } from '../../api/types'
import type { SplitRatio } from '../../format/splits'
import styles from '../../styles/admin.module.css'
import { Fields, Submit } from './Panel'
import { field } from './Problems'

export interface NewSplit extends SplitRatio {
  source: string
  note: string
}

export const KINDS = ['split', 'bonus'] as const

function kindOf(chosen: string) {
  return KINDS.find((kind) => kind === chosen) ?? null
}

export function StockSplitForm({
  row,
  isBusy,
  onSend,
  onCancel,
}: {
  row: StockSplitRow | null
  isBusy: boolean
  onSend: (split: NewSplit) => void
  onCancel: () => void
}) {
  const title = row ? `Change the split of ${row.symbol} on ${row.first_day}` : 'Enter a split or bonus'
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const form = new FormData(event.currentTarget)
    onSend({
      symbol: field(form, 'symbol'),
      first_day: field(form, 'first_day'),
      new_shares: Number(field(form, 'new_shares')),
      old_shares: Number(field(form, 'old_shares')),
      kind: kindOf(field(form, 'kind')),
      source: field(form, 'source'),
      note: field(form, 'note'),
    })
  }
  return (
    <form className={styles.form} onSubmit={submit} aria-label={title}>
      <h2>{title}</h2>
      <Fields>
        <label>
          Stock
          <input name="symbol" defaultValue={row?.symbol} required />
        </label>
        <label>
          First day at the new price
          <input name="first_day" type="date" defaultValue={row?.first_day} required />
        </label>
        <label>
          New shares
          <input name="new_shares" type="number" min={1} step={1} defaultValue={row?.new_shares} required />
        </label>
        <label>
          For old shares
          <input name="old_shares" type="number" min={1} step={1} defaultValue={row?.old_shares} required />
        </label>
        <label>
          Kind
          <select name="kind" defaultValue={row?.kind ?? ''} required={row === null}>
            <option value="">{row ? 'not known yet' : 'choose'}</option>
            {KINDS.map((kind) => (
              <option key={kind}>{kind}</option>
            ))}
          </select>
        </label>
        <label>
          Source
          <input name="source" defaultValue={row?.source} required />
        </label>
        <label>
          Note
          <input name="note" defaultValue={row?.note} />
        </label>
      </Fields>
      <Submit>
        <button type="submit" data-variant="primary" disabled={isBusy}>
          {row ? 'Save the change' : 'Enter the split'}
        </button>
        {row && (
          <button type="button" disabled={isBusy} onClick={onCancel}>
            Cancel
          </button>
        )}
      </Submit>
    </form>
  )
}

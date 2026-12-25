import { type FormEvent, useEffect, useRef, useState } from 'react'
import type { StockSplitRow } from '../../api/types'
import { EVENTS, factorOf, kindText, type SplitEvent } from '../../format/splits'
import styles from '../../styles/admin.module.css'
import { Fields, Submit } from './Panel'
import { field } from './Problems'

interface Entered {
  symbol: string
  first_day: string
  source: string
  note: string
}

interface BySharesGiven {
  new_shares: number
  old_shares: number
  kind: 'split' | 'bonus' | null
}

interface ByFactor {
  event: SplitEvent
  factor: string
}

export type NewSplit = Entered & (BySharesGiven | ByFactor)

export interface SplitStart {
  symbol: string
  first_day: string | null
}

export const KINDS = ['split', 'bonus'] as const

const EVENT_NAMES = Object.keys(EVENTS) as SplitEvent[]
const FACTOR_WORDS = 'The price as traded over the held one, from 1.02.'

function kindOf(chosen: string) {
  return KINDS.find((kind) => kind === chosen) ?? null
}

function eventOf(chosen: string) {
  return EVENT_NAMES.find((event) => event === chosen)
}

function ratioOf(form: FormData): BySharesGiven | ByFactor {
  const event = eventOf(field(form, 'kind'))
  if (event) {
    return { event, factor: field(form, 'factor') }
  }
  const shares = { new_shares: Number(field(form, 'new_shares')), old_shares: Number(field(form, 'old_shares')) }
  return { ...shares, kind: kindOf(field(form, 'kind')) }
}

export function StockSplitForm({
  row,
  start = null,
  isBusy,
  onSend,
  onCancel,
}: {
  row: StockSplitRow | null
  start?: SplitStart | null
  isBusy: boolean
  onSend: (split: NewSplit) => void
  onCancel: () => void
}) {
  const [chosen, setChosen] = useState<string>(row?.event ?? row?.kind ?? '')
  const form = useRef<HTMLFormElement>(null)
  useEffect(() => {
    if (start) {
      const next = start.first_day === null ? 'first_day' : 'kind'
      form.current?.querySelector<HTMLElement>(`[name="${next}"]`)?.focus()
    }
  }, [start])
  const title = row ? `Change the ${kindText(row)} of ${row.symbol} on ${row.first_day}` : 'Enter a split, bonus, rights issue or demerger'
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const entry = new FormData(event.currentTarget)
    onSend({
      symbol: field(entry, 'symbol'),
      first_day: field(entry, 'first_day'),
      ...ratioOf(entry),
      source: field(entry, 'source'),
      note: field(entry, 'note'),
    })
  }
  return (
    <form ref={form} className={styles.form} onSubmit={submit} aria-label={title}>
      <h2>{title}</h2>
      <Fields>
        <label>
          Stock
          <input name="symbol" defaultValue={row?.symbol ?? start?.symbol} required />
        </label>
        <label>
          First day at the new price
          <input name="first_day" type="date" defaultValue={row?.first_day ?? start?.first_day ?? undefined} required />
        </label>
        {eventOf(chosen) ? (
          <label>
            Factor
            <input name="factor" inputMode="decimal" defaultValue={row?.event ? factorOf(row) : undefined} aria-describedby="factor-words" required />
          </label>
        ) : (
          <>
            <label>
              New shares
              <input name="new_shares" type="number" min={1} step={1} defaultValue={row?.new_shares} required />
            </label>
            <label>
              For old shares
              <input name="old_shares" type="number" min={1} step={1} defaultValue={row?.old_shares} required />
            </label>
          </>
        )}
        <label>
          Kind
          <select name="kind" value={chosen} onChange={(event) => setChosen(event.target.value)} required={row === null}>
            <option value="">{row ? 'not known yet' : 'choose'}</option>
            {KINDS.map((kind) => (
              <option key={kind}>{kind}</option>
            ))}
            {EVENT_NAMES.map((event) => (
              <option key={event} value={event}>
                {EVENTS[event]}
              </option>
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
      {eventOf(chosen) && <p id="factor-words">{FACTOR_WORDS}</p>}
      <Submit>
        <button type="submit" data-variant="primary" disabled={isBusy}>
          {row ? 'Save the change' : 'Enter this row'}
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

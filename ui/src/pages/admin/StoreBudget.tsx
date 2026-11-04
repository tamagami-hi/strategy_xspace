import { type FormEvent, useState } from 'react'
import { marketKey, settingsKey, storageKey, useSend } from '../../api/queries/admin'
import type { BudgetSet, StoreState } from '../../api/types/admin'
import styles from '../../styles/admin.module.css'
import { useConfirm } from './Confirm'
import { BYTES_PER_GIB, enforcedText } from './format'
import { Problems } from './Problems'

const WHOLE_GIB = '[0-9]{1,10}'

function asked(store: StoreState, gib: number) {
  const change =
    store.budget_gib === null
      ? `Set the store's budget to ${gib} GiB.`
      : `Change the store's budget from ${store.budget_gib} GiB to ${gib} GiB.`
  const evicts = gib * BYTES_PER_GIB < store.used_bytes
  return evicts ? `${change} Days are evicted at once, least recently replayed first, until the store fits.` : change
}

export function StoreBudget({ store }: { store: StoreState }) {
  const { ask, question } = useConfirm()
  const set = useSend<number, BudgetSet>(
    'PUT',
    () => '/api/v1/admin/storage/budget',
    (gib) => ({ cache_budget_gib: gib }),
    [storageKey, marketKey, settingsKey],
  )
  const [typed, setTyped] = useState<string | null>(null)
  const shown = typed ?? (store.budget_gib === null ? '' : String(store.budget_gib))
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const gib = Number(shown.trim())
    ask(asked(store, gib), () => set.mutate(gib, { onSuccess: () => setTyped(null) }))
  }
  return (
    <fieldset className={styles.panel}>
      <legend>Budget</legend>
      <form className={styles.tools} onSubmit={submit} aria-label="Set the budget">
        <label>
          Budget, GiB
          <input
            inputMode="numeric"
            pattern={WHOLE_GIB}
            required
            value={shown}
            onChange={(event) => setTyped(event.target.value)}
          />
        </label>
        <button type="submit" disabled={set.isPending}>
          Set the budget
        </button>
      </form>
      <Problems error={set.error} />
      {set.isSuccess && (
        <p role="status">
          The budget is {set.data.cache_budget_gib} GiB: {enforcedText(set.data)}
        </p>
      )}
      {question}
    </fieldset>
  )
}

import { useState } from 'react'
import { useBookCharges } from '../api/queries/book'
import { usePlanChoices } from '../api/queries/runs'
import type { BookChargesShown, ChargesAsked, ManualBook } from '../api/types/book'
import { Choose } from '../builder/fields'
import { formatRupees } from '../format/rupees'
import { known } from '../format/unknown'
import { Problems } from '../pages/admin/Problems'
import { planChoices } from '../pages/runs/planCover'
import { replayStore } from '../replay/replayStore'
import { toneOf } from '../replay/tone'
import styles from '../styles/simulator.module.css'

const NO_BROKERAGE = 'excl. brokerage'
const UNKNOWN_WITH_CHARGES = 'the charges or the total are unknown'

const FLOOR = 'no freeze quantity in force'

function basisOf(shown: BookChargesShown) {
  const by = shown.brokerage_at_least === true ? `brokerage at least, by ${shown.plan}: ${FLOOR}` : `brokerage by ${shown.plan}`
  const plan = shown.plan === null ? NO_BROKERAGE : by
  return shown.unverified ? `${plan}, from unverified rates` : plan
}

function netNote(shown: BookChargesShown) {
  if (shown.net_paise === null) return UNKNOWN_WITH_CHARGES
  return shown.brokerage_at_least === true ? 'at most: gross at LTP less the charges' : 'gross at LTP less the charges'
}

function Figure({ label, paise, note }: { label: string; paise: number | null; note: string }) {
  return (
    <div role="group" aria-label={label} className={styles.figure}>
      <span className={styles.label}>{label}</span>
      <strong data-tone={toneOf(paise)}>{known(paise, formatRupees)}</strong>
      <span className={styles.muted}>{note}</span>
    </div>
  )
}

function Shown({ shown }: { shown: BookChargesShown }) {
  const charges = shown.charges_paise === null ? shown.unknown.join('; ') : basisOf(shown)
  return (
    <div className={styles.foot}>
      <Figure label="Charges" paise={shown.charges_paise} note={charges} />
      <Figure label="Net" paise={shown.net_paise} note={netNote(shown)} />
    </div>
  )
}

export function BookCharges({ id, book }: { id: string; book: ManualBook | null }) {
  const shown = book?.charges ?? null
  const on = shown !== null
  const plans = usePlanChoices(on)
  const charging = useBookCharges()
  const [problem, setProblem] = useState<Error | null>(null)
  const ask = (asked: ChargesAsked) => {
    setProblem(null)
    charging.mutateAsync({ id, asked }).then((answer) => replayStore.booked(id, answer), setProblem)
  }
  const choose = (plan: string) => ask(plan === '' ? { on: true } : { on: true, brokerage_plan_id: Number(plan) })
  return (
    <>
      <div className={styles.file}>
        <label className={styles.switch}>
          <input type="checkbox" checked={on} disabled={charging.isPending} onChange={(event) => ask({ on: event.target.checked })} />
          Show charges
        </label>
        {on && <Choose label="Brokerage plan" value={shown.plan_id === null ? '' : String(shown.plan_id)} options={planChoices(plans.data?.items ?? [])} onChange={choose} />}
      </div>
      <Problems error={problem ?? (plans.error as Error | null)} />
      {shown !== null && <Shown shown={shown} />}
    </>
  )
}

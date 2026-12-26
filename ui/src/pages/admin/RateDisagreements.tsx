import type { RateDisagreement, RateImportState, RateUndated } from '../../api/types/admin'
import { percentOfPpb } from '../../format/numbers'
import styles from '../../styles/admin.module.css'

export interface EntryDraft {
  effective_from: string
  rate_pct: string
  note: string
}

export interface CorrectionDraft {
  id: number
  rate_pct: string
  note: string
}

export interface Fixes {
  enter: (draft: EntryDraft) => void
  correct: (draft: CorrectionDraft) => void
}

function pct(ppb: number) {
  return `${percentOfPpb(ppb)}%`
}

export function disagreementText(found: RateDisagreement) {
  switch (found.kind) {
    case 'same_date':
      return `RBI's rate from ${found.effective_from} is ${pct(found.rbi_ppb)}, and the row from that date says ${pct(found.row_ppb)}.`
    case 'not_entered':
      return `RBI moved the rate to ${pct(found.rbi_ppb)} from ${found.effective_from}, and the table has no row from that date.`
    case 'observed': {
      const week = `In the week ended ${found.week_ended} RBI's rate was ${pct(found.rbi_ppb)}`
      if (found.row === null) {
        return `${week}, and the table has no rate in force.`
      }
      return `${week}, and the table's was ${pct(found.row.rate_ppb)}, from the row of ${found.row.effective_from}.`
    }
  }
}

export function undatedText(change: RateUndated['change']) {
  return `RBI moved the rate to ${pct(change.rate_ppb)} between ${change.last_week_before} and ${change.first_week_at_rate}, outside the MPC dates. Enter it by hand from RBI's press release's date.`
}

function Fix({ found, fixes }: { found: RateDisagreement; fixes: Fixes }) {
  if (found.kind === 'same_date') {
    const draft = { id: found.row_id, rate_pct: percentOfPpb(found.rbi_ppb), note: `RBI's rate from ${found.effective_from}` }
    return (
      <button type="button" onClick={() => fixes.correct(draft)}>
        Correct this row
      </button>
    )
  }
  const draft =
    found.kind === 'not_entered'
      ? { effective_from: found.effective_from, rate_pct: percentOfPpb(found.rbi_ppb), note: `RBI's change from ${found.effective_from}` }
      : { effective_from: '', rate_pct: percentOfPpb(found.rbi_ppb), note: `RBI's rate in the week ended ${found.week_ended}` }
  return (
    <button type="button" onClick={() => fixes.enter(draft)}>
      Enter this row
    </button>
  )
}

function lineKey(found: RateDisagreement) {
  return found.kind === 'observed' ? `${found.kind}:${found.week_ended}` : `${found.kind}:${found.effective_from}`
}

export function RateDisagreements({ state, fixes }: { state: RateImportState; fixes: Fixes }) {
  const { check, disagreements, undated } = state
  const open = undated.filter((each) => each.resolved_by === null)
  return (
    <>
      <section className={styles.panel} aria-label="Disagreements with RBI">
        <h2>Disagreements with RBI</h2>
        {disagreements.length === 0 ? (
          <p className={styles.note}>
            {check.week === null ? "Nothing to compare yet: no week of RBI's figures has been read" : "RBI's figures and the table agree"}
          </p>
        ) : (
          <ul className={styles.lines}>
            {disagreements.map((found) => (
              <li key={lineKey(found)}>
                <span>{disagreementText(found)}</span> <Fix found={found} fixes={fixes} />
              </li>
            ))}
          </ul>
        )}
      </section>
      {open.length > 0 && (
        <section className={styles.panel} aria-label="Undated changes">
          <h2>Undated changes</h2>
          <ul className={styles.lines}>
            {open.map((each) => (
              <li key={`${each.change.last_week_before}:${each.change.rate_ppb}`}>{undatedText(each.change)}</li>
            ))}
          </ul>
        </section>
      )}
    </>
  )
}

import type { RateCheck, RateWeekRead } from '../../api/types/admin'
import { rateOfPpb } from '../../format/numbers'
import { istDateTime } from '../../format/time'
import styles from '../../styles/admin.module.css'

const LOOKS: Record<RateCheck['answer'], string> = {
  same: styles.answerSame,
  different: styles.answerDifferent,
  not_checked: styles.answerUnchecked,
  no_rate: styles.answerMissing,
}

function readText(week: RateWeekRead) {
  return `(read ${istDateTime(week.read_ts)})`
}

function sameText(week: RateWeekRead, later: boolean) {
  const then = later && week.row ? ` as the rate in force then, ${rateOfPpb(week.row.rate_ppb)}` : ''
  return `Checked: RBI's figures for the week ended ${week.week_ended} say the same${then} ${readText(week)}.`
}

function differentText(week: RateWeekRead) {
  const held = week.row === null ? 'has no rate' : `says ${rateOfPpb(week.row.rate_ppb)}`
  return `Different: for the week ended ${week.week_ended} RBI's figures say ${rateOfPpb(week.rbi_ppb)} and this table ${held} ${readText(week)}. The disagreements below name the row to correct or enter.`
}

function Missing({ week }: { week: RateWeekRead | null }) {
  return (
    <>
      <p role="alert">No repo rate is in force today, so IV and Greeks are unknown. Enter a rate below.</p>
      {week && (
        <p>
          RBI&apos;s figures for the week ended {week.week_ended} say {rateOfPpb(week.rbi_ppb)} {readText(week)}.
        </p>
      )}
    </>
  )
}

function Compared({ answer, week, later }: { answer: RateCheck['answer']; week: RateWeekRead | null; later: boolean }) {
  if (week === null) {
    return <p>Not checked yet: no week of RBI&apos;s figures has been read.</p>
  }
  return answer === 'different' ? <p role="alert">{differentText(week)}</p> : <p>{sameText(week, later)}</p>
}

export function RateAnswer({ check: { answer, in_force: held, week } }: { check: RateCheck }) {
  const later = held !== null && week !== null && held.effective_from > week.week_ended
  return (
    <section className={`${styles.answer} ${LOOKS[answer]}`} aria-label="The rate in force">
      {held === null ? (
        <Missing week={week} />
      ) : (
        <>
          <p>
            In force: {rateOfPpb(held.rate_ppb)} since {held.effective_from}.
          </p>
          <Compared answer={answer} week={week} later={later} />
          {later && <p>RBI&apos;s weekly figures do not reach the rate from {held.effective_from} yet.</p>}
        </>
      )}
    </section>
  )
}

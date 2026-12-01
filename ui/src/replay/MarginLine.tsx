import type { ReplayMargin } from '../api/types/replay'
import { formatRupees } from '../format/rupees'
import { UNKNOWN, known } from '../format/unknown'
import styles from '../styles/replayPanel.module.css'
import type { MarginRead } from './useReplayMargin'

const LABEL = 'Margin in use'

function money(paise: number | null) {
  return known(paise, formatRupees)
}

const PRIOR = "the previous session's end-of-day file stood in until the day's first file"
const PARTIAL = 'the files were stored only in part'
const FLOOR = 'a floor: the delivery margin is not in it'

function partsText(margin: ReplayMargin) {
  const parts = `SPAN ${money(margin.span_paise)} · exposure ${money(margin.elm_paise)} · premium ${money(margin.premium_paise)}`
  const marks = [margin.prior_eod && PRIOR, margin.partial && PARTIAL, margin.excludes === 'delivery_margin' && FLOOR]
  return [parts, ...marks.filter((mark) => mark !== false)].join('; ')
}

function causesText(margin: ReplayMargin) {
  const words = [...new Set(margin.unknown.map((cause) => cause.words))]
  return words.length === 0 ? `Margin ${UNKNOWN}` : `Margin ${UNKNOWN}: ${words.join('; ')}`
}

function Shown({ margin }: { margin: ReplayMargin }) {
  if (margin.margin_paise === null) {
    return <p className={styles.marginUnknown}>{causesText(margin)}</p>
  }
  return (
    <>
      <span className={styles.label}>{LABEL}</span>
      <strong className={styles.marginValue} title={`from ${margin.files.join(', ')}`}>
        {formatRupees(margin.margin_paise)}
      </strong>
      <span className={styles.basis}>{partsText(margin)}</span>
    </>
  )
}

function waitingText(read: MarginRead) {
  if (!read.traded) {
    return 'nothing is held yet'
  }
  return read.isError ? `The margin could not be read (${read.error.message})` : 'reading the SPAN files…'
}

export function MarginLine({ read }: { read: MarginRead }) {
  const margin = read.traded ? read.data : undefined
  const unknown = margin !== undefined && margin.margin_paise === null
  return (
    <div role="group" aria-label={LABEL} className={styles.margin} data-unknown={unknown}>
      {margin === undefined ? (
        <>
          <span className={styles.label}>{LABEL}</span>
          <span className={styles.basis}>{waitingText(read)}</span>
        </>
      ) : (
        <Shown margin={margin} />
      )}
      {margin !== undefined && read.isError && read.traded && (
        <span className={styles.basis}>The margin could not be read again; this is as it was last read.</span>
      )}
    </div>
  )
}

import { Link } from '@tanstack/react-router'
import type { WhatIfOffer } from '../../api/types/whatif'
import type { EarlierDay, Explained } from '../../api/types/whatifEvents'
import { istTime } from '../../format/time'
import { known } from '../../format/unknown'
import { sourcesOn, whyRefused } from '../../pages/whatif/startDays'
import type { ReplaySession } from '../../replay/useReplaySession'
import styles from '../../styles/whatIfEvents.module.css'
import { addressOf } from '../address'
import { HOW_BESIDE, shownText } from './blockWords'
import { MINUTE_MS, isAnnounced, percentText, shownStretches, timesText } from './kinds'

export interface Openings {
  session: ReplaySession
  offer: WhatIfOffer
  minute: number
}

const OWN_MEASURE: Partial<Record<Explained['kind'], string>> = { large_gap: 'Gap', halt: 'From the evening before' }
const dayName = new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' })

function shortDay(day: string) {
  return dayName.format(Date.parse(`${day}T00:00:00Z`))
}

function Day({ of: { day, at_ts: at, words }, asks, openings }: { of: EarlierDay; asks: boolean; openings: Openings }) {
  const { session, offer, minute } = openings
  const refused = whyRefused(offer, day)
  const name = shortDay(day)
  const [first, ...others] = sourcesOn(offer, day)
  const own = session.source ?? 'seconds'
  const search = addressOf({ underlying: session.underlying, date: day, minute: istTime(minute), source: others.includes(own) ? own : first })
  return (
    <>
      {refused === null ? (
        <Link to="/what-if" search={search} title={words ?? undefined}>
          {name}
        </Link>
      ) : (
        name
      )}
      {asks && <small>{at === null ? 'minute not entered' : istTime(at)}</small>}
      {refused !== null && <small>{refused}</small>}
    </>
  )
}

function ownText(percent: number, isGap: boolean) {
  const sign = percent < 0 ? '−' : '+'
  return `${isGap ? sign : ''}${percentText(percent)}`
}

function heads(each: Explained) {
  const own = OWN_MEASURE[each.kind]
  const spans = shownStretches(each).map(({ by, from_ts: from, to_ts: to }) => (by === 'close' ? 'To the close' : `${Math.round((to - from) / MINUTE_MS)} min`))
  return ['Day', ...(own === undefined ? [] : [own]), ...spans]
}

function Went({ went }: { went: EarlierDay['went'][number] | undefined }) {
  return went === null || went === undefined ? (
    <td className={styles.uncounted}>not counted</td>
  ) : (
    <td>
      {percentText(went.percent)}
      <small>{known(went.times, timesText)}</small>
    </td>
  )
}

function DayTable({ each, openings }: { each: Explained; openings: Openings }) {
  const stretches = shownStretches(each)
  const hasOwn = OWN_MEASURE[each.kind] !== undefined
  return (
    <table className={styles.days}>
      <thead>
        <tr>
          {heads(each).map((head) => (
            <th key={head} scope="col">
              {head}
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        {each.days.map((of) => (
          <tr key={of.day}>
            <th scope="row">
              <Day of={of} asks={isAnnounced(each)} openings={openings} />
            </th>
            {hasOwn && <td>{known(of.percent, (percent) => ownText(percent, each.kind === 'large_gap'))}</td>}
            {stretches.map(({ by }, at) => (
              <Went key={by} went={of.went[at]} />
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  )
}

export function EarlierDays({ each, openings }: { each: Explained; openings: Openings }) {
  const shown = shownText(each)
  if (each.days.length === 0) {
    return null
  }
  return (
    <>
      {each.kind === 'few_days' ? (
        <ul className={styles.list}>
          {each.days.map((of) => (
            <li key={of.day}>
              <Day of={of} asks={false} openings={openings} />
            </li>
          ))}
        </ul>
      ) : (
        <DayTable each={each} openings={openings} />
      )}
      {shownStretches(each).length > 0 && <p className={styles.small}>{HOW_BESIDE}</p>}
      {shown !== null && <p className={styles.small}>{shown}</p>}
    </>
  )
}

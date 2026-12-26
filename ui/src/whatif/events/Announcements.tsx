import { type RefObject, useState } from 'react'
import type { PictureAnswer } from '../../api/types/whatif'
import type { EventKind, Explained } from '../../api/types/whatifEvents'
import { istTime } from '../../format/time'
import { Dismissible } from '../../replay/Afloat'
import afloat from '../../styles/replayAfloat.module.css'
import styles from '../../styles/whatIfEvents.module.css'
import { BEHIND } from './ShortWarnings'
import { MINUTE_MS, daysOf, earlierDays, isAnnounced, percentText } from './kinds'

interface AnnouncementsProps {
  picture: PictureAnswer | null
  position: number
  after: RefObject<HTMLElement | null>
  onExplain: (kind: EventKind) => void
}

type Announced = Explained & { at_ts: number }

const STANDS_MS = 15 * MINUTE_MS
const NEXT = 'within the next 15 minutes'

function hasMinute(each: Explained): each is Announced {
  return isAnnounced(each) && each.at_ts !== null
}

function useLatest(picture: PictureAnswer | null) {
  const newest = picture?.explained ?? null
  const [held, setHeld] = useState(newest)
  if (newest !== null && newest !== held) {
    setHeld(newest)
  }
  return newest ?? held ?? []
}

function earlierText(each: Explained) {
  const { earlier, quarter_hour: quarter } = each
  if (earlier.days === 0) {
    return `No earlier ${daysOf(each, 1)} is held.`
  }
  if (quarter === null || quarter.furthest_percent === null) {
    return `On no earlier ${daysOf(each, 1)} can the next 15 minutes be counted.`
  }
  const { days, middle_percent: middle, furthest_percent: furthest } = quarter
  const went = `On ${earlierDays(each, days)} the index went`
  return middle === null
    ? `${went} ${percentText(furthest)} away at the furthest ${NEXT}, either way.`
    : `${went} ${percentText(middle)} away ${NEXT}, the middle one, and ${percentText(furthest)} at the furthest, either way.`
}

function noticeText(each: Announced) {
  const now = each.kind === 'budget' ? 'the Budget speech begins now' : 'the RBI announces its decision now'
  return `${istTime(each.at_ts)}: ${now}. ${earlierText(each)}`
}

function Announcement({ each, position, after, onExplain }: { each: Announced } & Omit<AnnouncementsProps, 'picture'>) {
  const { at_ts: at, kind } = each
  const [earliest, setEarliest] = useState(position)
  const [isClosed, setClosed] = useState(false)
  if (position < earliest) {
    setEarliest(position)
  }
  if (isClosed && position < at) {
    setClosed(false)
  }
  if (isClosed || earliest > at || position < at || position >= at + STANDS_MS) {
    return null
  }
  return (
    <Dismissible name={`the notice of ${istTime(at)}`} after={after} onDismiss={() => setClosed(true)}>
      <div className={`${afloat.notice} ${styles.announced}`}>
        <p role="status">{noticeText(each)}</p>
        <button type="button" onClick={() => onExplain(kind)}>
          {BEHIND}
        </button>
      </div>
    </Dismissible>
  )
}

export function Announcements({ picture, ...rest }: AnnouncementsProps) {
  return useLatest(picture)
    .filter(hasMinute)
    .map((each) => <Announcement key={each.kind} each={each} {...rest} />)
}

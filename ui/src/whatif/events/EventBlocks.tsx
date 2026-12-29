import { useEffect, useRef } from 'react'
import type { PictureAnswer } from '../../api/types/whatif'
import type { Explained } from '../../api/types/whatifEvents'
import styles from '../../styles/whatIfEvents.module.css'
import { openingOf } from '../early'
import type { WhatIfPartProps } from '../part'
import { whyMissing } from '../reasonWords'
import { EarlierDays } from './EarlierDays'
import { blockGoal } from './blockGoal'
import { type Facts, NOT_ENTERED, earlierText, stretchTexts, unknowingText, whatText } from './blockWords'
import { inOrder, titleOf } from './kinds'

type BlocksProps = Pick<WhatIfPartProps, 'session' | 'offer' | 'setting' | 'picture'>

const NOTHING = 'Nothing special is entered or seen for this day.'
const NOT_YET = 'Whether this is a special day is told with the first picture.'

function EventBlock({ each, facts, session, offer }: { each: Explained; facts: Facts } & Pick<BlocksProps, 'session' | 'offer'>) {
  const { kind } = each
  const { picture } = facts
  const box = useRef<HTMLElement>(null)
  useEffect(() => {
    const reveal = () => {
      if (blockGoal.take(kind)) {
        box.current?.focus({ preventScroll: true })
        box.current?.scrollIntoView({ block: 'start' })
      }
    }
    reveal()
    return blockGoal.watch(reveal)
  }, [kind])
  const earlier = earlierText(each)
  return (
    <section ref={box} aria-label={titleOf(kind)} tabIndex={-1} className={styles.block}>
      <h3>{titleOf(kind)}</h3>
      <p>{whatText(each, facts)}</p>
      {each.missing.at_ts === 'minute_not_entered' && <p>{NOT_ENTERED}</p>}
      {earlier !== null && <p>{earlier}</p>}
      {stretchTexts(each, picture).map((words) => (
        <p key={words}>{words}</p>
      ))}
      <p>{unknowingText(each)}</p>
      <EarlierDays each={each} openings={{ session, offer, minute: picture.minute_ts }} />
    </section>
  )
}

function whyNone({ explained, missing = {} }: PictureAnswer) {
  return explained ? NOTHING : `Whether this is a special day is unknown: ${whyMissing(missing, 'explained')}.`
}

export function EventBlocks({ session, offer, setting, picture }: BlocksProps) {
  if (picture === null) {
    return <p className={styles.small}>{NOT_YET}</p>
  }
  const explained = inOrder(picture.explained ?? [])
  if (explained.length === 0) {
    return <p>{whyNone(picture)}</p>
  }
  const facts = { picture, setting, underlying: session.underlying, opens: openingOf(session) }
  return explained.map((each) => <EventBlock key={each.kind} each={each} facts={facts} session={session} offer={offer} />)
}

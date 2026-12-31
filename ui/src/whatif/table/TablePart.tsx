import { replayStore } from '../../replay/replayStore'
import styles from '../../styles/whatIfTable.module.css'
import type { WhatIfPartProps } from '../part'
import { SIDES, type Side } from '../sides'
import { useInView } from '../useInView'
import { TableCard } from './TableCard'
import { nearestStrike } from './cards'
import { ruleText } from './tableWords'
import { useTables } from './useTables'

const NO_STRIKES: readonly number[] = []

export function TablePart({ session, setting, picture }: WhatIfPartProps) {
  const { cards, add, remove, change } = useTables(session.id, setting)
  const { isInView, watch } = useInView()
  const strikes = session.chain?.strikes ?? NO_STRIKES
  const addAtTheMoney = (side: Side) => {
    const atm = setting.strikes.at_the_money_paise
    const index = replayStore.kept()?.view.state?.spot_paise ?? atm
    if (index !== null && strikes.length > 0) {
      add(side, nearestStrike(strikes, index))
    }
  }
  return (
    <div ref={watch} className={styles.part}>
      <p className={styles.means}>{ruleText(session.underlying)}</p>
      {picture === null && <p className={styles.held}>The table is read with the first picture.</p>}
      {picture !== null &&
        cards.map((card) => (
          <TableCard key={card.id} {...{ card, session, picture }} isSeen={isInView} onChange={(more) => change(card.id, more)} onRemove={() => remove(card.id)} />
        ))}
      <div role="group" aria-label="Add a table" className={styles.adds}>
        <p>{`Add a table, at the strike nearest to ${session.underlying}`}</p>
        {Object.entries(SIDES).map(([side, name]) => (
          <button key={side} type="button" disabled={strikes.length === 0} onClick={() => addAtTheMoney(side as Side)}>
            {`+ ${name.charAt(0).toUpperCase()}${name.slice(1)}`}
          </button>
        ))}
      </div>
    </div>
  )
}

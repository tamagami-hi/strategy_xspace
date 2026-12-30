import type { ReactNode } from 'react'
import styles from '../../styles/whatIfTable.module.css'
import { type Card, FIRST_GOAL, LATER, STEPS, type Shows, WITHIN, type Wrong } from './cards'

const PAISE = 100
const SHOWN: readonly (readonly [Shows, string])[] = [
  ['worth', 'Worth, in points'],
  ['change', 'Change from now'],
  ['buyer', 'Buyer, ₹ a lot'],
  ['seller', 'Seller, ₹ a lot'],
]
const SPANS: Record<number, string> = { 0: 'this minute', 15: '15 minutes', 30: '30 minutes', 60: '1 hour', 120: '2 hours' }

function Choice<Value extends string | number>({
  name,
  value,
  offered,
  onChoose,
}: {
  name: string
  value: Value
  offered: readonly (readonly [Value, string])[]
  onChoose: (value: Value) => void
}) {
  return (
    <label>
      {name}
      <select value={value} onChange={(event) => onChoose(offered[event.target.selectedIndex][0])}>
        {offered.map(([each, words]) => (
          <option key={each} value={each}>
            {words}
          </option>
        ))}
      </select>
    </label>
  )
}

function Goal({ goes, wrongId, isWrong, onChange }: { goes: NonNullable<Card['goes']>; wrongId: string; isWrong: boolean; onChange: (more: Partial<Card>) => void }) {
  return (
    <>
      <label>
        My volatility, in %
        <input
          type="number"
          step="any"
          inputMode="decimal"
          value={goes.percent}
          onChange={(event) => onChange({ goes: { ...goes, percent: event.target.value } })}
          {...(isWrong ? { 'aria-invalid': true, 'aria-describedby': wrongId } : {})}
        />
      </label>
      <Choice name="Reached within" value={goes.within} offered={WITHIN.map((each) => [each, SPANS[each]])} onChoose={(within) => onChange({ goes: { ...goes, within } })} />
    </>
  )
}

export function TableChoices({ card, wrong, wrongId, onChange }: { card: Card; wrong: Wrong | null; wrongId: string; onChange: (more: Partial<Card>) => void }): ReactNode {
  const { step, show, down, later, goes } = card
  return (
    <div className={styles.choices}>
      <Choice name="Levels apart" value={step} offered={STEPS.map((each) => [each, `${each / PAISE} points`])} onChoose={(chosen) => onChange({ step: chosen })} />
      <Choice name="Cells show" value={show} offered={SHOWN} onChoose={(chosen) => onChange({ show: chosen })} />
      {down === 'volatility' ? (
        <Choice name="At" value={later} offered={LATER.map((each) => [each, each === 0 ? SPANS[each] : `in ${SPANS[each]}`])} onChoose={(chosen) => onChange({ later: chosen })} />
      ) : (
        <Choice
          name="Volatility"
          value={goes === null ? 'rule' : 'own'}
          offered={[
            ['rule', 'As our rule expects'],
            ['own', 'Goes to my level'],
          ]}
          onChoose={(chosen) => onChange({ goes: chosen === 'own' ? FIRST_GOAL : null })}
        />
      )}
      {down === 'time' && goes !== null && <Goal goes={goes} wrongId={wrongId} isWrong={wrong === 'percent'} onChange={onChange} />}
    </div>
  )
}

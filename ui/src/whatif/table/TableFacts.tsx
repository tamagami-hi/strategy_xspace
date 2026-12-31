import { useState } from 'react'
import type { TableAnswer } from '../../api/types/whatifTable'
import { istTime } from '../../format/time'
import styles from '../../styles/whatIfTable.module.css'
import type { Figure, Typed, Wrong } from './cards'

const PAISE = 100

function followed(answer: TableAnswer | undefined): Record<Figure, string> {
  const rupees = (paise: number | null | undefined, digits: number) => (paise === null || paise === undefined ? '' : (paise / PAISE).toFixed(digits))
  return {
    index: rupees(answer?.now.index_paise, 1),
    price: rupees(answer?.now.price_paise, 2),
    at: answer === undefined ? '' : istTime(answer.now.ts),
    wanted: rupees(answer?.wanted_paise, 2),
  }
}

export function TableFacts({
  underlying,
  answer,
  typed,
  wrong,
  wrongId,
  onTyped,
}: {
  underlying: string
  answer: TableAnswer | undefined
  typed: Typed
  wrong: Wrong | null
  wrongId: string
  onTyped: (typed: Typed) => void
}) {
  const market = followed(answer)
  const [held, setHeld] = useState<{ figure: Figure; text: string } | null>(null)
  const without = (figure: Figure) => Object.fromEntries(Object.entries(typed).filter(([each]) => each !== figure))
  const change = (figure: Figure, text: string) => onTyped(figure === 'at' && text === '' ? without(figure) : { ...typed, [figure]: text })
  const named: readonly (readonly [Figure, string])[] = [
    ['index', underlying],
    ['price', 'Price now'],
    ['at', 'Time'],
    ['wanted', 'Price to see'],
  ]
  return (
    <div className={styles.facts}>
      {named.map(([figure, name]) => (
        <label key={figure}>
          {name}
          <input
            {...(figure === 'at' ? { type: 'time' } : { type: 'number', step: 'any', inputMode: 'decimal' as const })}
            value={typed[figure] ?? (held?.figure === figure ? held.text : market[figure])}
            data-typed={typed[figure] !== undefined}
            onChange={(event) => change(figure, event.target.value)}
            onFocus={() => setHeld({ figure, text: market[figure] })}
            onBlur={(event) => {
              setHeld(null)
              if (event.target.value === '' && typed[figure] !== undefined) {
                onTyped(without(figure))
              }
            }}
            {...(wrong === figure ? { 'aria-invalid': true, 'aria-describedby': wrongId } : {})}
          />
        </label>
      ))}
    </div>
  )
}

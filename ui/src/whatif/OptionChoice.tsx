import type { ReactNode } from 'react'
import { strikeText } from '../format/strike'
import { SIDES, type Side } from './sides'

interface OptionChoiceProps {
  strikes: readonly number[]
  strike: string
  side: Side
  children?: ReactNode
  onStrike: (strike: string) => void
  onSide: (side: Side) => void
}

export function OptionChoice({ strikes, strike, side, children, onStrike, onSide }: OptionChoiceProps) {
  return (
    <>
      <select aria-label="Strike" value={strike} onChange={(event) => onStrike(event.target.value)}>
        {children}
        {strikes.map((each) => (
          <option key={each} value={each}>
            {strikeText(each)}
          </option>
        ))}
      </select>
      <select aria-label="Option" value={side} onChange={(event) => onSide(event.target.value as Side)}>
        {Object.entries(SIDES).map(([each, name]) => (
          <option key={each} value={each}>
            {name}
          </option>
        ))}
      </select>
    </>
  )
}

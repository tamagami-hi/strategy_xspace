import type { ReadingAnswer } from '../api/types/whatif'
import { strikeText } from '../format/strike'
import styles from '../styles/whatIfTime.module.css'
import { OptionChoice } from './OptionChoice'
import { type Chosen, STRADDLE } from './useContract'

const AT_THE_MONEY = 'at the money'

interface ContractChoiceProps {
  chosen: Chosen
  contract: string
  held: number | null
  strikes: readonly number[]
  reading: ReadingAnswer | undefined
  onChosen: (chosen: Chosen) => void
}

export function ContractChoice({ chosen, contract, held, strikes, reading, onChosen }: ContractChoiceProps) {
  const { strike, side } = chosen
  const at = contract !== STRADDLE ? held : reading?.contract === STRADDLE ? reading.strike_paise : null
  return (
    <div role="group" aria-label="For" className={styles.choice}>
      <span>For</span>
      <OptionChoice
        strikes={strikes}
        strike={String(strike ?? AT_THE_MONEY)}
        side={side}
        onStrike={(each) => onChosen({ side, strike: each === AT_THE_MONEY ? null : Number(each) })}
        onSide={(each) => onChosen({ side: each, strike })}
      >
        <option value={AT_THE_MONEY}>At the money</option>
      </OptionChoice>
      {strike === null && at !== null && <small>{`held at ${strikeText(at)}`}</small>}
    </div>
  )
}

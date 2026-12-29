import type { ReadingAnswer } from '../api/types/whatif'
import { strikeText } from '../format/strike'
import styles from '../styles/whatIfTime.module.css'
import { STRADDLE, contractName } from './useContract'

export function ContractChoice({
  contract,
  offered,
  underlying,
  reading,
  onContract,
}: {
  contract: string
  offered: readonly string[]
  underlying: string
  reading: ReadingAnswer | undefined
  onContract: (contract: string) => void
}) {
  const held = reading?.contract === STRADDLE ? reading.strike_paise : null
  return (
    <>
      <label className={styles.choice}>
        <span>For</span>
        <select value={contract} onChange={(event) => onContract(event.target.value)}>
          {offered.map((each) => (
            <option key={each} value={each}>
              {contractName(each, underlying)}
            </option>
          ))}
        </select>
      </label>
      {contract === STRADDLE && held !== null && <small>{`held at ${strikeText(held)}`}</small>}
    </>
  )
}

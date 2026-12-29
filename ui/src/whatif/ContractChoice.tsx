import styles from '../styles/whatIfTime.module.css'
import { strikeText } from '../format/strike'
import { STRADDLE, contractName } from './useContract'

export function ContractChoice({
  contract,
  offered,
  underlying,
  atm,
  onContract,
}: {
  contract: string
  offered: readonly string[]
  underlying: string
  atm: number | null
  onContract: (contract: string) => void
}) {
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
      {contract === STRADDLE && atm !== null && <small>{`held at ${strikeText(atm)}`}</small>}
    </>
  )
}

import styles from '../styles/whatIfTime.module.css'
import { contractName } from './useContract'

export function ContractChoice({
  contract,
  offered,
  underlying,
  onContract,
}: {
  contract: string
  offered: readonly string[]
  underlying: string
  onContract: (contract: string) => void
}) {
  return (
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
  )
}

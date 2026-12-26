import styles from '../../styles/whatIfWhy.module.css'
import { SPREADS } from './spreadWords'

export function SpreadChoice({ times, onTimes }: { times: number; onTimes: (times: number) => void }) {
  return (
    <label className={styles.spread}>
      <span>The spread</span>
      <select value={times} onChange={(event) => onTimes(Number(event.target.value))}>
        {SPREADS.map(([each, name]) => (
          <option key={each} value={each}>
            {name}
          </option>
        ))}
      </select>
    </label>
  )
}

import styles from '../../styles/whatIfWhy.module.css'
import { useIsWhole } from './useShownStrikes'

export function MoreStrikes({ near, whole }: { near: number; whole: number }) {
  const [isWhole, setWhole] = useIsWhole()
  if (near >= whole) {
    return null
  }
  return (
    <button type="button" className={styles.more} onClick={() => setWhole(!isWhole)}>
      {isWhole ? `Show the ${near} around the money` : `Show all ${whole} strikes`}
    </button>
  )
}

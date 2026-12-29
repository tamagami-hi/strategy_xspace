import type { ReplaySpeed } from '../api/types/replay'
import styles from '../styles/replayTransport.module.css'
import { SPEEDS } from './speeds'

export function SpeedButtons({ speed, onSpeed }: { speed: ReplaySpeed | undefined; onSpeed: (speed: ReplaySpeed) => void }) {
  return (
    <div role="group" aria-label="Speed" className={styles.speeds}>
      {SPEEDS.map((each) => (
        <button key={each} type="button" aria-pressed={each === speed} onClick={() => onSpeed(each)}>
          {each}x
        </button>
      ))}
    </div>
  )
}

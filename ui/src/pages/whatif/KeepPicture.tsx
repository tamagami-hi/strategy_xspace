import type { PictureAnswer } from '../../api/types/whatif'
import { istTime } from '../../format/time'
import styles from '../../styles/whatIf.module.css'
import type { Keeping } from './useKeeping'

const KEPT = 'The paths of this picture are the ones that are ranked.'

function keepHint(minute: number) {
  const at = istTime(minute)
  return `Rank the paths of ${at} from now on. Going back before ${at} gives this up.`
}

export function KeepPicture({ picture, isKeeping, onKeep }: { picture: PictureAnswer | null } & Pick<Keeping, 'isKeeping' | 'onKeep'>) {
  const since = picture?.ranked?.since_ts
  if (picture === null || since === undefined) {
    return null
  }
  const isKept = since === picture.minute_ts
  const isHeld = isKept || isKeeping
  return (
    <>
      <button
        type="button"
        className={styles.keep}
        aria-disabled={isHeld}
        title={isKept ? KEPT : keepHint(picture.minute_ts)}
        onClick={isHeld ? undefined : () => onKeep(picture)}
      >
        Keep this picture
      </button>
      <p className={styles.fact}>{`Paths ranked since ${istTime(since)}`}</p>
    </>
  )
}

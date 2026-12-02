import type { Outcome } from '../../api/queries/sharing'
import styles from '../../styles/share.module.css'

export function Told({ outcomes }: { outcomes: readonly Outcome[] | undefined }) {
  if (!outcomes || outcomes.length === 0) {
    return null
  }
  return (
    <ul className={styles.told} aria-label="What was sent">
      {outcomes.map(({ username, said, refused }) => (
        <li key={username} data-refused={refused || undefined}>
          {said}
        </li>
      ))}
    </ul>
  )
}

import styles from '../styles/results.module.css'

export function readOnlyText(sharedBy: string | null, owner: string | null) {
  if (sharedBy) {
    return `Read only: shared by ${sharedBy}`
  }
  return owner ? `Read only: ${owner}'s` : null
}

export function ReadOnlyLine({ sharedBy = null, owner = null }: { sharedBy?: string | null; owner?: string | null }) {
  const text = readOnlyText(sharedBy, owner)
  return text === null ? null : <span className={styles.readOnly}>{text}</span>
}

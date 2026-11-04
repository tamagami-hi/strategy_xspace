import styles from '../styles/components.module.css'

export function FailedRead({ what, error }: { what: string; error: Error | null }) {
  if (!error) {
    return null
  }
  return (
    <p role="alert" className={styles.failed}>
      {what} could not be read: {error.message}
    </p>
  )
}

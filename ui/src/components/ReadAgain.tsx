import styles from '../styles/steady.module.css'

interface Reread {
  isError: boolean
  error: Error | null
  data: unknown
}

export function ReadAgain({ what, query }: { what: string; query: Reread }) {
  if (!query.isError || query.data === undefined || query.error === null) {
    return null
  }
  return (
    <p role="status" className={styles.readAgain}>
      {what} could not be read again ({query.error.message}); this is as it was last read.
    </p>
  )
}

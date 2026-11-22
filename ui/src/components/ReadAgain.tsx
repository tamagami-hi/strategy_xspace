import styles from '../styles/steady.module.css'

export interface Reread {
  isError: boolean
  error: Error | null
  data: unknown
  isPlaceholderData?: boolean
}

export function wasRead(query: Reread) {
  return query.data !== undefined && query.isPlaceholderData !== true
}

export function ReadAgain({ what, query }: { what: string; query: Reread }) {
  if (!query.isError || !wasRead(query) || query.error === null) {
    return null
  }
  return (
    <p role="status" className={styles.readAgain}>
      {what} could not be read again ({query.error.message}); this is as it was last read.
    </p>
  )
}

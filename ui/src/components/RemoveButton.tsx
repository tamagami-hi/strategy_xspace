import styles from '../styles/components.module.css'

export function RemoveButton({
  name,
  onAsk,
  blocked,
  row = false,
}: {
  name: string
  onAsk: () => void
  blocked?: string
  row?: boolean
}) {
  return (
    <>
      {blocked !== undefined && !row && <span className={styles.kept}>{blocked}</span>}
      <button
        type="button"
        data-variant={row ? 'ghost' : 'danger'}
        className={row ? styles.rowRemove : undefined}
        aria-label={`Remove ${name}`}
        aria-haspopup="dialog"
        aria-disabled={blocked !== undefined || undefined}
        title={blocked}
        onClick={blocked === undefined ? onAsk : undefined}
      >
        Remove
      </button>
    </>
  )
}

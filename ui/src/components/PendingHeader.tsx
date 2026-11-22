import { PageHeader } from '../pages/shell/PageHeader'
import styles from '../styles/steady.module.css'

const BLANK_LINE = ' '

export function PendingHeader({ title, meta = false, actions = false }: { title: string; meta?: boolean; actions?: boolean }) {
  return (
    <PageHeader
      title={title}
      meta={meta ? <span aria-hidden="true">{BLANK_LINE}</span> : undefined}
      actions={actions ? <span className={styles.reservedAction} aria-hidden="true" /> : undefined}
    />
  )
}

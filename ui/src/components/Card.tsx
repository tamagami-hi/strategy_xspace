import type { ReactNode } from 'react'
import styles from '../styles/components.module.css'
import { CloseIcon } from './icons'

export function Card({
  title,
  description,
  actions,
  label,
  wide = false,
  children,
}: {
  title?: ReactNode
  description?: ReactNode
  actions?: ReactNode
  label?: string
  wide?: boolean
  children: ReactNode
}) {
  const named = label ?? (typeof title === 'string' ? title : undefined)
  return (
    <section className={styles.card} aria-label={named} data-wide={wide || undefined}>
      {(title || actions) && (
        <div className={styles.cardHead}>
          <div className={styles.cardTitle}>
            {title && <h2>{title}</h2>}
            {description && <p>{description}</p>}
          </div>
          {actions && <div className={styles.cardActions}>{actions}</div>}
        </div>
      )}
      {children}
    </section>
  )
}

export function Chip({
  label,
  pressed,
  onToggle,
  onRemove,
}: {
  label: string
  pressed?: boolean
  onToggle?: () => void
  onRemove?: () => void
}) {
  if (onRemove) {
    return (
      <span className={styles.chip} data-on="true">
        {label}
        <button type="button" className={styles.chipRemove} aria-label={`Remove ${label}`} onClick={onRemove}>
          <CloseIcon />
        </button>
      </span>
    )
  }
  return (
    <button
      type="button"
      className={styles.chip}
      aria-pressed={pressed}
      data-on={pressed || undefined}
      onClick={onToggle}
    >
      {label}
    </button>
  )
}

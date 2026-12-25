import type { ReactNode } from 'react'
import styles from '../styles/components.module.css'
import { CloseIcon } from './icons'

export function Card({
  title,
  description,
  actions,
  label,
  wide = false,
  beside = false,
  level = 2,
  children,
}: {
  title?: ReactNode
  description?: ReactNode
  actions?: ReactNode
  label?: string
  wide?: boolean
  beside?: boolean
  level?: 2 | 3
  children: ReactNode
}) {
  const named = label ?? (typeof title === 'string' ? title : undefined)
  const Heading = level === 2 ? 'h2' : 'h3'
  return (
    <section className={styles.card} aria-label={named} data-wide={wide || undefined} data-level={level}>
      {(title || actions) && (
        <div className={styles.cardHead} data-beside={beside || undefined}>
          <div className={styles.cardTitle}>
            {title && <Heading>{title}</Heading>}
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

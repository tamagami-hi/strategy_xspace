import styles from '../styles/expiry.module.css'

export const EXPIRY_DAY = 'Expiry day'
export const EXPIRY_WORDS = 'expiry day'
export const EXPIRY_GLYPH = '◆'
export const EXPIRY_SAYS = "the underlying's nearest options expire that day, as that day's own option chain names them"

export function isExpiryDay(date: string, expiry: string | null | undefined): boolean {
  return expiry === date
}

function expiryText(date: string, text: string, marked: boolean): string {
  return marked ? `${date} ${EXPIRY_GLYPH} ${EXPIRY_WORDS}${text.slice(date.length)}` : text
}

export function ExpiryMark({ className }: { className?: string }) {
  return (
    <span className={className === undefined ? styles.mark : `${styles.mark} ${className}`} title={EXPIRY_DAY} aria-hidden="true">
      {EXPIRY_GLYPH}
    </span>
  )
}

interface DayOptionProps {
  date: string
  expiry: string | null | undefined
  text: string
  disabled?: boolean
}

export function DayOption({ date, expiry, text, disabled }: DayOptionProps) {
  const marked = isExpiryDay(date, expiry)
  return (
    <option value={date} disabled={disabled} className={marked ? styles.option : undefined} title={marked ? EXPIRY_DAY : undefined}>
      {expiryText(date, text, marked)}
    </option>
  )
}

export function ExpiryKey() {
  return (
    <p className={styles.key}>
      <ExpiryMark /> <strong>{EXPIRY_DAY}</strong>: {EXPIRY_SAYS}
    </p>
  )
}

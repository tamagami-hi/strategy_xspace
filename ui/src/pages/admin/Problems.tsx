import { ApiError } from '../../api/client'
import styles from '../../styles/admin.module.css'
export function Problems({ error }: { error: Error | null }) {
  if (!error) {
    return null
  }
  const details = error instanceof ApiError ? error.details : []
  return (
    <div role="alert">
      <p className={styles.problem}>{error.message}</p>
      {details.length > 0 && (
        <ul>
          {details.map((detail) => (
            <li key={detail.path} className={styles.problem}>
              {detail.path}: {detail.problem}
            </li>
          ))}
        </ul>
      )}
    </div>
  )
}
export function field(form: FormData, name: string) {
  return String(form.get(name) ?? '').trim()
}
export function optional(form: FormData, name: string) {
  return field(form, name) || null
}
export function whole(form: FormData, name: string) {
  const text = field(form, name)
  return text === '' ? null : Number(text)
}

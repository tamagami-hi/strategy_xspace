import { ApiError } from '../../api/client'
import type { Problem } from '../../api/types'
import styles from '../../styles/admin.module.css'
function pathAndProblem(detail: Problem) {
  return `${detail.path}: ${detail.problem}`
}
export function Problems({
  error,
  detailText = pathAndProblem,
}: {
  error: Error | null
  detailText?: (detail: Problem) => string
}) {
  if (!error) {
    return null
  }
  const told = error instanceof ApiError ? error.details : []
  const details = detailText === pathAndProblem ? told.filter(({ path }) => path !== undefined) : told
  return (
    <div role="alert">
      <p className={styles.problem}>{error.message}</p>
      {details.length > 0 && (
        <ul>
          {details.map((detail, index) => (
            <li key={index} className={styles.problem}>
              {detailText(detail)}
            </li>
          ))}
        </ul>
      )}
    </div>
  )
}
export function problemsOf(error: Error) {
  return <Problems error={error} />
}
export function field(form: FormData, name: string) {
  return String(form.get(name) ?? '').trim()
}
export function optional(form: FormData, name: string) {
  return field(form, name) || null
}

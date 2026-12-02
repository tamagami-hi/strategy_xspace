import { useEffect, useId, useRef } from 'react'
import { ApiError } from '../api/client'
import { useValidate } from '../api/queries/strategies'
import styles from '../styles/builder.module.css'
import { Wrapping } from './fields'

export const EXPRESSION_PAUSE_MS = 400

function useCheckAsTyped(text: string, spec: unknown) {
  const check = useValidate()
  const checked = useRef(text)
  const latest = useRef(spec)
  useEffect(() => {
    latest.current = spec
  })
  useEffect(() => {
    if (text === checked.current) {
      return undefined
    }
    if (text.trim() === '') {
      checked.current = text
      check.reset()
      return undefined
    }
    const timer = setTimeout(() => {
      checked.current = text
      check.mutate(latest.current)
    }, EXPRESSION_PAUSE_MS)
    return () => clearTimeout(timer)
  }, [text])
  return check
}

export function ExpressionField({
  label,
  value,
  onChange,
  spec,
  path,
}: {
  label: string
  value: string
  onChange: (value: string) => void
  spec: unknown
  path: string
}) {
  const check = useCheckAsTyped(value, spec)
  const problems = useId()
  const details = check.error instanceof ApiError ? check.error.details : []
  const near = details.filter((issue) => issue.path !== undefined && (path.startsWith(issue.path) || issue.path.startsWith(path)))
  const settled = check.isSuccess || (check.error instanceof ApiError && check.error.code === 'validation_failed')
  return (
    <div className={styles.expression}>
      <Wrapping label={label} value={value} onChange={onChange} path={path} describedBy={near.length > 0 ? problems : undefined} />
      {near.length > 0 && (
        <ul id={problems} className={styles.issues} aria-label={`${label}: problems`}>
          {near.map((issue, index) => (
            <li key={index}>{issue.message ?? issue.problem}</li>
          ))}
        </ul>
      )}
      {settled && near.length === 0 && <p className={styles.note}>No problem in the expression.</p>}
      {check.isError && !settled && <p className={styles.problem}>{check.error.message}</p>}
    </div>
  )
}

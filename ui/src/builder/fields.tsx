import type { ReactNode } from 'react'
import type { Problem } from '../api/types'
import styles from '../styles/builder.module.css'

export function Section({
  title,
  prefix,
  issues,
  children,
}: {
  title: string
  prefix: string
  issues: Problem[]
  children: ReactNode
}) {
  const own = issues.filter((issue) => issue.path?.startsWith(prefix))
  return (
    <fieldset className={styles.section} aria-invalid={own.length > 0}>
      <legend>{title}</legend>
      {children}
      {own.length > 0 && (
        <ul className={styles.issues} aria-label={`${title}: problems`}>
          {own.map((issue, index) => (
            <li key={index}>
              {issue.path}: {issue.message ?? issue.problem}
            </li>
          ))}
        </ul>
      )}
    </fieldset>
  )
}

export function Text({
  label,
  value,
  onChange,
  type = 'text',
  disabled = false,
}: {
  label: string
  value: string
  onChange: (value: string) => void
  type?: 'text' | 'time'
  disabled?: boolean
}) {
  return (
    <label>
      {label}
      <input
        type={type}
        step={type === 'time' ? 1 : undefined}
        value={value}
        disabled={disabled}
        onChange={(event) => onChange(event.target.value)}
      />
    </label>
  )
}

export function Choose<T extends string>({
  label,
  value,
  options,
  onChange,
}: {
  label: string
  value: T
  options: readonly (readonly [T, string])[]
  onChange: (value: T) => void
}) {
  return (
    <label>
      {label}
      <select value={value} onChange={(event) => onChange(event.target.value as T)}>
        {options.map(([option, text]) => (
          <option key={option} value={option}>
            {text}
          </option>
        ))}
      </select>
    </label>
  )
}

export function Chips<T extends string | number>({
  label,
  all,
  chosen,
  onChange,
  disabled = false,
}: {
  label: string
  all: readonly T[]
  chosen: readonly T[]
  onChange: (chosen: T[]) => void
  disabled?: boolean
}) {
  return (
    <div role="group" aria-label={label} className={styles.chips}>
      <span>{label}</span>
      {all.map((each) => (
        <label key={each}>
          <input
            type="checkbox"
            checked={chosen.includes(each)}
            disabled={disabled}
            onChange={(event) =>
              onChange(event.target.checked ? all.filter((one) => one === each || chosen.includes(one)) : chosen.filter((one) => one !== each))
            }
          />
          {each}
        </label>
      ))}
    </div>
  )
}

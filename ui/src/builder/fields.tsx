import { type ReactNode, createContext, useContext } from 'react'
import type { Problem } from '../api/types'
import styles from '../styles/builder.module.css'
import { bound, boundName } from './values'

export interface FieldState {
  issues: Problem[]
  parameters: string[]
}

export const FieldContext = createContext<FieldState>({ issues: [], parameters: [] })

export function isWarning(issue: Problem) {
  return (issue.code ?? issue.problem ?? '').startsWith('W_')
}

function useMarked(path: string | undefined) {
  const { issues } = useContext(FieldContext)
  if (path === undefined) {
    return undefined
  }
  const named = (issue: Problem) => issue.path === path || issue.path?.startsWith(`${path}/`)
  return issues.some((issue) => !isWarning(issue) && named(issue)) ? true : undefined
}

export function Section({
  title,
  prefix,
  issues,
  children,
}: {
  title: string
  prefix: string | readonly string[]
  issues: Problem[]
  children: ReactNode
}) {
  const prefixes = typeof prefix === 'string' ? [prefix] : prefix
  const own = issues.filter((issue) => prefixes.some((each) => issue.path?.startsWith(each)))
  const problems = own.filter((issue) => !isWarning(issue))
  const warnings = own.filter(isWarning)
  return (
    <fieldset className={styles.section} aria-invalid={problems.length > 0}>
      <legend>{title}</legend>
      {children}
      {problems.length > 0 && (
        <ul className={styles.issues} aria-label={`${title}: problems`}>
          {problems.map((issue, index) => (
            <li key={index}>
              {issue.path}: {issue.message ?? issue.problem}
            </li>
          ))}
        </ul>
      )}
      {warnings.length > 0 && (
        <ul className={styles.warnings} aria-label={`${title}: warnings`}>
          {warnings.map((issue, index) => (
            <li key={index}>
              {issue.code}: {issue.message}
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
  path,
}: {
  label: string
  value: string
  onChange: (value: string) => void
  type?: 'text' | 'time' | 'date'
  disabled?: boolean
  path?: string
}) {
  return (
    <label>
      {label}
      <input
        type={type}
        step={type === 'time' ? 1 : undefined}
        value={value}
        disabled={disabled}
        aria-invalid={useMarked(path)}
        onChange={(event) => onChange(event.target.value)}
      />
    </label>
  )
}

export function Numeric({
  label,
  value,
  onChange,
  type = 'text',
  path,
}: {
  label: string
  value: string
  onChange: (value: string) => void
  type?: 'text' | 'time'
  path?: string
}) {
  const { parameters } = useContext(FieldContext)
  const name = boundName(value)
  const names = name === null || parameters.includes(name) ? parameters : [...parameters, name]
  const options = names.map((each) => [each, `parameter ${each}`] as const)
  return (
    <>
      <Text
        label={label}
        value={name ?? value}
        type={name === null ? type : 'text'}
        disabled={name !== null}
        onChange={onChange}
        path={path}
      />
      {names.length > 0 && (
        <Choose
          label={`${label}: set to`}
          value={name ?? ''}
          options={[['', 'a value'], ...options]}
          onChange={(chosen) => onChange(chosen === '' ? '' : bound(chosen))}
        />
      )}
    </>
  )
}

export function Choose<T extends string>({
  label,
  value,
  options,
  onChange,
  path,
}: {
  label: string
  value: T
  options: readonly (readonly [T, string, boolean?])[]
  onChange: (value: T) => void
  path?: string
}) {
  return (
    <label>
      {label}
      <select value={value} aria-invalid={useMarked(path)} onChange={(event) => onChange(event.target.value as T)}>
        {options.map(([option, text, disabled]) => (
          <option key={option} value={option} disabled={disabled}>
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

const CHECKS = [
  ['ltp', 'LTP'],
  ['touch', 'touch'],
  ['candle_close', 'candle close'],
] as const

const TIMEFRAMES = ['1m', '3m', '5m', '10m', '15m', '30m', '60m', '1d'].map((each) => [each, each] as const)

export function CheckOn<T extends string>({
  label,
  kind,
  timeframe,
  onKind,
  onTimeframe,
  path,
}: {
  label: string
  kind: T
  timeframe: string
  onKind: (kind: T) => void
  onTimeframe: (timeframe: string) => void
  path?: string
}) {
  return (
    <>
      <Choose label={label} value={kind as string} options={CHECKS} onChange={(chosen) => onKind(chosen as T)} path={path} />
      {kind === 'candle_close' && <Choose label={`${label}: timeframe`} value={timeframe} options={TIMEFRAMES} onChange={onTimeframe} />}
    </>
  )
}

import { type KeyboardEvent, type ReactNode, createContext, useContext } from 'react'
import type { Problem } from '../api/types'
import styles from '../styles/builder.module.css'
import measure from '../styles/fieldUnit.module.css'
import { pathWords } from './plainPath'
import { type SectionKey, isWarning, ownIssues, sectionOf } from './sections'
import { bound, boundName } from './values'

export interface FieldState {
  issues: Problem[]
  parameters: string[]
  sectionIds: string
}

export const FieldContext = createContext<FieldState>({ issues: [], parameters: [], sectionIds: 'builder' })

export function sectionId(prefix: string, key: SectionKey) {
  return `${prefix}-${key}`
}

function useMarked(path: string | undefined, wrong = false) {
  const { issues } = useContext(FieldContext)
  const named = (issue: Problem) => issue.path === path || issue.path?.startsWith(`${path}/`)
  const refused = path !== undefined && issues.some((issue) => !isWarning(issue) && named(issue))
  return wrong || refused ? true : undefined
}

function IssueLists({ title, own }: { title: string; own: Problem[] }) {
  const problems = own.filter((issue) => !isWarning(issue))
  const warnings = own.filter(isWarning)
  return (
    <>
      {problems.length > 0 && (
        <ul className={styles.issues} aria-label={`${title}: problems`}>
          {problems.map((issue, index) => (
            <li key={index} title={issue.path}>
              {pathWords(issue.path)}: {issue.message ?? issue.problem}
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
    </>
  )
}

export function Section({
  title,
  prefix,
  issues,
  id,
  children,
}: {
  title: string
  prefix: string | readonly string[]
  issues: Problem[]
  id?: string
  children: ReactNode
}) {
  const own = ownIssues(issues, typeof prefix === 'string' ? [prefix] : prefix)
  return (
    <fieldset
      id={id}
      tabIndex={id === undefined ? undefined : -1}
      className={styles.section}
      aria-invalid={own.some((issue) => !isWarning(issue))}
    >
      <legend className={styles.sectionHead}>
        <h2>{title}</h2>
      </legend>
      {children}
      <IssueLists title={title} own={own} />
    </fieldset>
  )
}

export function SectionFor({ of, issues, children }: { of: SectionKey; issues: Problem[]; children: ReactNode }) {
  const { sectionIds } = useContext(FieldContext)
  const { title, prefixes } = sectionOf(of)
  return (
    <Section title={title} prefix={prefixes} issues={issues} id={sectionId(sectionIds, of)}>
      {children}
    </Section>
  )
}

export function Text({
  label,
  value,
  onChange,
  type = 'text',
  disabled = false,
  figure = false,
  path,
  wrong,
  unit,
}: {
  label: string
  value: string
  onChange: (value: string) => void
  type?: 'text' | 'time' | 'date'
  disabled?: boolean
  figure?: boolean
  path?: string
  wrong?: boolean
  unit?: string
}) {
  const input = (
    <input
      type={type}
      className={figure || type !== 'text' ? styles.figure : undefined}
      step={type === 'time' ? 1 : undefined}
      value={value}
      disabled={disabled}
      aria-invalid={useMarked(path, wrong)}
      onChange={(event) => onChange(event.target.value)}
    />
  )
  if (unit === undefined) {
    return (
      <label>
        {label}
        {input}
      </label>
    )
  }
  return (
    <label className={measure.measured}>
      <span className={measure.name}>{label}</span>
      {input}
      <span className={measure.unit}>{` ${unit}`}</span>
    </label>
  )
}

const LINE_BREAK = /\r\n|\r|\n/g

function stayOnOneLine(event: KeyboardEvent<HTMLTextAreaElement>) {
  if (event.key === 'Enter') {
    event.preventDefault()
  }
}

interface WrappingProps {
  label: string
  value: string
  onChange: (value: string) => void
  path: string
  describedBy?: string
}

export function Wrapping({ label, value, onChange, path, describedBy }: WrappingProps) {
  return (
    <label>
      {label}
      <textarea
        rows={2}
        spellCheck={false}
        value={value}
        aria-invalid={useMarked(path)}
        aria-describedby={describedBy}
        onKeyDown={stayOnOneLine}
        onChange={(event) => onChange(event.target.value.replace(LINE_BREAK, ' '))}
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
  wrong,
  unit,
}: {
  label: string
  value: string
  onChange: (value: string) => void
  type?: 'text' | 'time'
  path?: string
  wrong?: boolean
  unit?: string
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
        figure
        onChange={onChange}
        path={path}
        wrong={wrong}
        unit={unit}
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
  wrong,
  disabled = false,
}: {
  label: string
  value: T
  options: readonly (readonly [T, string, boolean?])[]
  onChange: (value: T) => void
  path?: string
  wrong?: boolean
  disabled?: boolean
}) {
  return (
    <label>
      {label}
      <select value={value} disabled={disabled} aria-invalid={useMarked(path, wrong)} onChange={(event) => onChange(event.target.value as T)}>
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
  path,
}: {
  label: string
  all: readonly T[]
  chosen: readonly T[]
  onChange: (chosen: T[]) => void
  disabled?: boolean
  path?: string
}) {
  return (
    <div role="group" aria-label={label} aria-invalid={useMarked(path)} className={styles.chips}>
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

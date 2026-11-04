import { Link, useNavigate } from '@tanstack/react-router'
import { ApiError } from '../../api/client'
import { useStrategies } from '../../api/queries/strategies'
import type { Problem } from '../../api/types'
import type { SetupSpec } from '../../api/types/runs'
import { Choose, Section } from '../../builder/fields'
import styles from '../../styles/runs.module.css'
import { filtersText, slippageText } from './baseView'
import { SourceCalendar } from './DayCalendar'
import { type Backing, type RunForm, daySources, underlyingOf } from './setup'
import type { DteQuestion } from './useSetup'

function dayCount(days: number) {
  return days === 1 ? '1 day' : `${days} days`
}

function instrumentText(name: string, instrument: Backing['instruments'][number]) {
  const trusted = instrument.trusted_days === undefined ? '' : `, ${instrument.trusted_days} with a trusted axis`
  return `${name} ${instrument.instrument}: ${dayCount(instrument.days)} in the range${trusted}`
}

export function RangeSection({
  spec,
  form,
  onChange,
  range,
  found,
}: {
  spec: SetupSpec
  form: RunForm
  onChange: (change: Partial<RunForm>) => void
  range: { from: string; to: string } | null
  found: Backing
}) {
  const left = found.untrustedDays ?? []
  return (
    <Section title="The range" prefix="/range" issues={[]}>
      <div className={styles.row}>
        <label>
          From
          <input
            type="date"
            value={range?.from ?? ''}
            onChange={(event) => onChange({ range: { from: event.target.value, to: range?.to ?? '' } })}
          />
        </label>
        <label>
          To
          <input
            type="date"
            value={range?.to ?? ''}
            onChange={(event) => onChange({ range: { from: range?.from ?? '', to: event.target.value } })}
          />
        </label>
      </div>
      {found.instruments.map((instrument) => (
        <p key={instrument.instrument} className={styles.note}>
          {instrumentText(underlyingOf(spec).name, instrument)}
        </p>
      ))}
      {range &&
        daySources(spec).map((source) => <SourceCalendar key={source} source={source} from={range.from} to={range.to} />)}
      {left.length > 0 && (
        <>
          <p className={styles.note}>Left out, their strike axis may be wrong (row 28): {left.join(', ')}</p>
          <label className={styles.check}>
            <input
              type="checkbox"
              checked={form.includeUntrusted}
              onChange={(event) => onChange({ includeUntrusted: event.target.checked })}
            />
            Include them
          </label>
        </>
      )}
    </Section>
  )
}

export function BaseViewSection({ spec }: { spec: SetupSpec }) {
  return (
    <Section title="The base view" prefix="/base" issues={[]}>
      <p className={styles.plain}>
        {filtersText(spec.filters)}; {slippageText(spec.slippage.pct_of_premium)}
      </p>
      <p className={styles.note}>
        {spec.strategy_type.type === 'intraday'
          ? 'Applied after the run, changeable on the result'
          : 'Its filters run inside the test and change only by a new version'}
      </p>
    </Section>
  )
}

export function DteSection({ question }: { question: DteQuestion }) {
  return (
    <Section title="The DTE filter" prefix="/filters/dte" issues={[]}>
      <p role="note" className={styles.warning}>
        {question.message}
      </p>
      <div className={styles.row}>
        <button type="button" aria-pressed={question.choice === 'continue'} onClick={() => question.choose('continue')}>
          Continue without the DTE filter
        </button>
        <button type="button" aria-pressed={question.choice === 'stop'} onClick={() => question.choose('stop')}>
          Stop
        </button>
      </div>
      {question.choice === 'continue' && <p className={styles.note}>The run goes without the DTE filter, and its results will say so</p>}
      {question.choice === 'stop' && <p className={styles.note}>Stopped: a new version without the DTE filter runs as it is</p>}
    </Section>
  )
}

export function Reasons({ reasons }: { reasons: string[] }) {
  if (reasons.length === 0) {
    return null
  }
  return (
    <ul className={styles.reasons} aria-label="Why the range cannot be backtested">
      {reasons.map((reason) => (
        <li key={reason}>{reason}</li>
      ))}
    </ul>
  )
}

function detailText(detail: Problem) {
  if ('from_date' in detail && 'to_date' in detail) {
    return `The hold-out runs from ${String(detail.from_date)} to ${String(detail.to_date)}: choose a range clear of it`
  }
  return detail.path ? `${detail.path}: ${detail.message ?? detail.problem}` : detail.message
}

export function StartProblems({ error }: { error: Error | null }) {
  if (error === null) {
    return null
  }
  const details = error instanceof ApiError ? error.details : []
  return (
    <div role="alert" className={styles.problem}>
      <p>{error.message}</p>
      <ul>
        {details.map(detailText).map((text) => (
          <li key={text}>{text}</li>
        ))}
      </ul>
    </div>
  )
}

export function StrategyPicker({ to }: { to: '/runs/new' | '/sweeps/new' }) {
  const strategies = useStrategies()
  const navigate = useNavigate()
  const rows = strategies.data?.items ?? []
  if (strategies.isError) {
    return (
      <p role="alert" className={styles.problem}>
        {strategies.error.message}
      </p>
    )
  }
  if (strategies.isSuccess && rows.length === 0) {
    return (
      <div className={styles.row}>
        <span className={styles.note}>No strategy yet</span>
        <Link to="/strategies/new">Build one</Link>
      </div>
    )
  }
  return (
    <div className={styles.fields}>
      <Choose
        label="Strategy"
        value=""
        options={[['', 'choose one'], ...rows.map((row) => [row.id, row.name] as const)]}
        onChange={(strategy) => void navigate({ to, search: { strategy } })}
      />
    </div>
  )
}

export function VersionPicker({
  versions,
  version,
  onVersion,
}: {
  versions: { version: number }[]
  version: number
  onVersion: (version: number) => void
}) {
  if (versions.length < 2) {
    return null
  }
  return (
    <div className={styles.fields}>
      <Choose
        label="Version"
        value={String(version)}
        options={versions.map((each) => [String(each.version), String(each.version)] as const)}
        onChange={(chosen) => onVersion(Number(chosen))}
      />
    </div>
  )
}

import { Link, useNavigate } from '@tanstack/react-router'
import { useId, useState } from 'react'
import { ApiError } from '../../api/client'
import { useStrategies } from '../../api/queries/strategies'
import type { Problem } from '../../api/types'
import type { SetupSpec } from '../../api/types/runs'
import { Choose, Text } from '../../builder/fields'
import { counted } from '../../format/counts'
import styles from '../../styles/runs.module.css'
import layout from '../../styles/setup.module.css'
import { filtersText, slippageText } from './baseView'
import { SourceCalendar } from './DayCalendar'
import { type Backing, type RunForm, benchmarkOf, daySources, underlyingOf } from './setup'
import { SetupProblems, SetupSection, SetupWarning } from './SetupSection'
import { SETUP_TITLES, setupId } from './setupSections'
import { SPECIAL_NOTE, SpecialSessionsField } from './SpecialSessionsField'
import type { DteQuestion } from './useSetup'

const BENCHMARK_NOTE =
  "Optional. The yearly Sharpe ratio the strategy has to beat, worked as the run's Sharpe is: daily net P&L on the capital, less the risk-free rate where one is entered, over a year of sessions. Without it, and without capital, the results say what they need. It changes no fill or P&L, and it stays as set once the run starts."

function instrumentText(name: string, instrument: Backing['instruments'][number]) {
  const trusted = instrument.trusted_days === undefined ? '' : `, ${instrument.trusted_days} with a trusted axis`
  return `${name} ${instrument.instrument}: ${counted(instrument.days, 'days')} in the range${trusted}`
}

export function BenchmarkSection({ form, onChange }: { form: RunForm; onChange: (change: Partial<RunForm>) => void }) {
  const { problem } = benchmarkOf(form.benchmark)
  return (
    <SetupSection title={SETUP_TITLES.benchmark} id={setupId('benchmark')}>
      <div className={layout.fields}>
        <Text label="Benchmark Sharpe, annualised" value={form.benchmark} onChange={(benchmark) => onChange({ benchmark })} />
      </div>
      <p className={styles.note}>{BENCHMARK_NOTE}</p>
      {problem && <p className={styles.problem}>{problem}</p>}
    </SetupSection>
  )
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
  const [shown, setShown] = useState(false)
  const calendar = useId()
  return (
    <SetupSection title={SETUP_TITLES.range} id={setupId('range')}>
      <div className={layout.fields}>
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
      <div className={layout.fields}>
        <SpecialSessionsField value={form.specialSessions} onChange={(specialSessions) => onChange({ specialSessions })} />
      </div>
      <p className={styles.note}>{SPECIAL_NOTE}</p>
      {found.instruments.map((instrument) => (
        <p key={instrument.instrument} className={styles.note}>
          {instrumentText(underlyingOf(spec).name, instrument)}
        </p>
      ))}
      {range && (
        <>
          <button
            type="button"
            data-variant="ghost"
            className={layout.fold}
            aria-expanded={shown}
            aria-controls={calendar}
            onClick={() => setShown(!shown)}
          >
            Show the calendar
          </button>
          <div id={calendar}>
            {daySources(spec).map((source) => (
              <SourceCalendar key={source} source={source} from={range.from} to={range.to} shown={shown} />
            ))}
          </div>
        </>
      )}
      {left.length > 0 && (
        <>
          <p className={styles.note}>Left out, their strike axis may be wrong: {left.join(', ')}</p>
          <label>
            <input
              type="checkbox"
              checked={form.includeUntrusted}
              onChange={(event) => onChange({ includeUntrusted: event.target.checked })}
            />
            Include them
          </label>
        </>
      )}
    </SetupSection>
  )
}

export function BaseViewSection({ spec }: { spec: SetupSpec }) {
  return (
    <SetupSection title={SETUP_TITLES.base} id={setupId('base')}>
      <p className={styles.plain}>
        {filtersText(spec.filters)}; {slippageText(spec.slippage.pct_of_premium)}
      </p>
      <p className={styles.note}>
        {spec.strategy_type.type === 'intraday'
          ? 'Applied after the run, changeable on the result'
          : 'Its filters run inside the test and change only by a new version'}
      </p>
    </SetupSection>
  )
}

export function DteSection({ question }: { question: DteQuestion }) {
  return (
    <SetupSection title={SETUP_TITLES.dte} id={setupId('dte')}>
      <SetupWarning>{question.message}</SetupWarning>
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
    </SetupSection>
  )
}

export function Reasons({ reasons }: { reasons: string[] }) {
  if (reasons.length === 0) {
    return null
  }
  return (
    <SetupProblems>
      <ul aria-label="Why the range cannot be backtested">
        {reasons.map((reason) => (
          <li key={reason}>{reason}</li>
        ))}
      </ul>
    </SetupProblems>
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
    <SetupProblems alert>
      <div>
        <p>{error.message}</p>
        <ul>
          {details.map(detailText).map((text) => (
            <li key={text}>{text}</li>
          ))}
        </ul>
      </div>
    </SetupProblems>
  )
}

export function StrategyPicker({ to }: { to: '/runs/new' | '/sweeps/new' }) {
  const strategies = useStrategies()
  const navigate = useNavigate()
  const rows = strategies.data?.items ?? []
  if (strategies.isError && strategies.data === undefined) {
    return (
      <p role="alert" className={styles.problem}>
        {strategies.error.message}
      </p>
    )
  }
  if (strategies.data !== undefined && rows.length === 0) {
    return (
      <div className={`${layout.panel} ${layout.picker}`}>
        <span className={styles.note}>No strategy yet</span>
        <Link to="/strategies/new">Build one</Link>
      </div>
    )
  }
  return (
    <div className={`${layout.panel} ${layout.picker}`}>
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

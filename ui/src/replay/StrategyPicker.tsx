import type { Range } from '../api/queries/strategies'
import type { FillModel } from '../api/types'
import type { StrategyRow } from '../api/types/strategies'
import { paise } from '../builder/draft'
import { Choose } from '../builder/fields'
import { Problems, problemsOf } from '../pages/admin/Problems'
import { PlanCover } from '../pages/runs/PlanCover'
import { planChoices } from '../pages/runs/planCover'
import { modelChosen } from '../pages/runs/setup'
import styles from '../styles/replay.module.css'
import { CandleFields } from '../pages/runs/DataFields'
import { type CandleForm, timeframeOf } from '../pages/runs/dataChoice'
import { StandInNotes } from '../pages/runs/StandInNotes'
import { DelayField } from './DelayField'
import { type StrategyChoice, tradesIt } from './useStrategyChoice'
import { ReadFailure, failedFirst } from '../components/ReadFailure'

const FILL_MODELS: [FillModel, string][] = [
  ['next_touch', "next second's bid or ask"],
  ['same_touch', "the same second's bid or ask, optimistic"],
  ['ltp', "the second's last traded price, the most optimistic"],
]

interface CoveredProps {
  choice: StrategyChoice
  range: Range | null
  candles: boolean
  timeframe: string
}

function Covered({ choice, range, candles, timeframe }: CoveredProps) {
  const { strategy, version, plan, plans, rows, legs, kinds } = choice.covering
  return (
    <>
      <ReadFailure what="The brokerage plans" query={plans} alone={problemsOf} />
      <ReadFailure what="The legs of the version" query={legs} alone={problemsOf} />
      <PlanCover plans={rows} chosen={plan} kinds={kinds} range={range} />
      <StandInNotes
        strategy={strategy}
        version={version}
        range={range}
        mode={candles ? 'ohlc' : 'per_second'}
        timeframe={timeframe}
        includeUntrusted={false}
      />
    </>
  )
}

function attachesText({ run, runOnMinutes, covering }: StrategyChoice) {
  const strategy = run.data?.strategy
  if (!strategy) {
    return 'Reading the run…'
  }
  const bars = runOnMinutes ? `, on its ${run.data?.bar_timeframe ?? 'minute'} minute bars` : ''
  const attaches = `Attaches the run's strategy: ${strategy.name}, version ${strategy.version}${bars}`
  return covering.name === null ? attaches : `${attaches}, with its brokerage plan, ${covering.name}`
}

function RunNote({ choice, range }: { choice: StrategyChoice; range: Range | null }) {
  const { run, held, closes } = choice
  const strategy = run.data?.strategy
  if (held) {
    const name = strategy ? `, ${strategy.name} version ${strategy.version},` : ''
    return (
      <p className={styles.note}>
        The run's strategy{name} stays off until {closes}. The day can be watched without it.
      </p>
    )
  }
  if (failedFirst(run)) {
    return <Problems error={run.error} />
  }
  return (
    <>
      <p className={styles.note}>{attachesText(choice)}</p>
      <Covered choice={choice} range={range} candles={choice.runOnMinutes} timeframe={run.data?.bar_timeframe ?? ''} />
    </>
  )
}

function heldText({ statusKnown, closes }: StrategyChoice) {
  return statusKnown
    ? `A strategy can be attached again at ${closes}. The day can be watched without one.`
    : 'The market status is not known yet, so no strategy can be attached.'
}

const ON_MINUTES = { offer: { seconds: null, minutes: null }, data: 'minutes' as const, oneMinuteOnly: null, withBoth: false }

function Fills({ choice, candles }: { choice: StrategyChoice; candles: boolean }) {
  const { picked, onPicked } = choice
  if (candles) {
    const onChange = (change: Partial<CandleForm>) => onPicked({ ...picked, candles: { ...picked.candles, ...change } })
    return <CandleFields form={picked.candles} onChange={onChange} choice={ON_MINUTES} />
  }
  return (
    <>
      <label>
        Fills at
        <select
          value={picked.fillModel}
          onChange={(event) => onPicked({ ...picked, ...modelChosen(event.target.value as FillModel, picked.fillDelay) })}
        >
          {FILL_MODELS.map(([model, label]) => (
            <option key={model} value={model}>
              {label}
            </option>
          ))}
        </select>
      </label>
      <DelayField
        fillModel={picked.fillModel}
        fillDelay={picked.fillDelay}
        onChange={(change) => onPicked({ ...picked, ...change })}
      />
    </>
  )
}

function PickedDetails({ choice, range, candles }: { choice: StrategyChoice; range: Range | null; candles: boolean }) {
  const { picked, onPicked, versions, latest, covering } = choice
  const badCapital = typeof paise(picked.capital) === 'string'
  return (
    <div className={styles.settings}>
      <label>
        Version
        <select
          value={picked.version ?? latest ?? ''}
          onChange={(event) => onPicked({ ...picked, version: Number(event.target.value) })}
        >
          {versions.map(({ version }) => (
            <option key={version} value={version}>
              version {version}
            </option>
          ))}
        </select>
      </label>
      <Fills choice={choice} candles={candles} />
      <label>
        Capital, ₹
        <input
          value={picked.capital}
          inputMode="decimal"
          onChange={(event) => onPicked({ ...picked, capital: event.target.value })}
        />
        {badCapital && <span className={styles.problem}>Capital must be a sum of rupees</span>}
      </label>
      <Choose
        label="Brokerage plan"
        value={picked.plan}
        options={planChoices(covering.rows)}
        onChange={(plan) => onPicked({ ...picked, plan })}
      />
      <Covered choice={choice} range={range} candles={candles} timeframe={timeframeOf(picked.candles, null)} />
    </div>
  )
}

function StrategyOption({ row, underlying }: { row: StrategyRow; underlying: string }) {
  return (
    <option value={row.id} disabled={!tradesIt(row.underlyings, underlying)}>
      {`${row.name} (${row.underlyings.join(', ')})`}
    </option>
  )
}

export function StrategySelect({
  choice,
  fromRun,
  underlying,
}: {
  choice: StrategyChoice
  fromRun: boolean
  underlying: string
}) {
  const { strategies, picked, onPicked, held } = choice
  if (fromRun) {
    return null
  }
  return (
    <label>
      Strategy
      <select
        value={picked.strategy}
        disabled={held}
        onChange={(event) => onPicked({ ...picked, strategy: event.target.value, version: null })}
      >
        <option value="">none, only watch the day</option>
        {(strategies.data?.items ?? []).map((each) => (
          <StrategyOption key={each.id} row={each} underlying={underlying} />
        ))}
      </select>
    </label>
  )
}

export function StrategySettings({
  choice,
  fromRun,
  underlying,
  date,
  candles = false,
}: {
  choice: StrategyChoice
  fromRun: boolean
  underlying: string
  date: string
  candles?: boolean
}) {
  const { strategies, picked, held } = choice
  const rows = strategies.data?.items ?? []
  const range = date === '' ? null : { from: date, to: date }
  if (fromRun) {
    return <RunNote choice={choice} range={range} />
  }
  return (
    <>
      {picked.strategy !== '' && !held && <PickedDetails choice={choice} range={range} candles={candles} />}
      {!held && rows.some((each) => !tradesIt(each.underlyings, underlying)) && (
        <p className={styles.note}>A strategy that does not trade {underlying} cannot be attached to this day.</p>
      )}
      {held && <p className={styles.note}>{heldText(choice)}</p>}
      <ReadFailure what="The strategies" query={strategies} alone={problemsOf} />
    </>
  )
}

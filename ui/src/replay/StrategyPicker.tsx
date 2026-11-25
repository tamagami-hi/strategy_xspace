import type { Range } from '../api/queries/strategies'
import type { FillModel } from '../api/types'
import type { StrategyRow } from '../api/types/strategies'
import { paise } from '../builder/draft'
import { Choose } from '../builder/fields'
import { Problems, problemsOf } from '../pages/admin/Problems'
import { FillDelayField } from '../pages/runs/FillDelayField'
import { PlanCover } from '../pages/runs/PlanCover'
import { planChoices } from '../pages/runs/planCover'
import { modelChosen } from '../pages/runs/setup'
import styles from '../styles/replay.module.css'
import { type StrategyChoice, tradesIt } from './useStrategyChoice'
import { ReadFailure, failedFirst } from '../components/ReadFailure'

const FILL_MODELS: [FillModel, string][] = [
  ['next_touch', "next second's bid or ask"],
  ['same_touch', "the same second's bid or ask, optimistic"],
  ['ltp', "the second's last traded price, the most optimistic"],
]

function Covered({ choice, range }: { choice: StrategyChoice; range: Range | null }) {
  const { plan, plans, rows, legs, kinds } = choice.covering
  return (
    <>
      <ReadFailure what="The brokerage plans" query={plans} alone={problemsOf} />
      <ReadFailure what="The legs of the version" query={legs} alone={problemsOf} />
      <PlanCover plans={rows} chosen={plan} kinds={kinds} range={range} />
    </>
  )
}

function attachesText({ run, covering }: StrategyChoice) {
  const strategy = run.data?.strategy
  if (!strategy) {
    return 'Reading the run…'
  }
  const attaches = `Attaches the run's strategy: ${strategy.name}, version ${strategy.version}`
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
      <Covered choice={choice} range={range} />
    </>
  )
}

function heldText({ statusKnown, closes }: StrategyChoice) {
  return statusKnown
    ? `A strategy can be attached again at ${closes}. The day can be watched without one.`
    : 'The market status is not known yet, so no strategy can be attached.'
}

function PickedDetails({ choice, range }: { choice: StrategyChoice; range: Range | null }) {
  const { picked, onPicked, versions, latest, covering } = choice
  const badCapital = typeof paise(picked.capital) === 'string'
  return (
    <>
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
      <div role="radiogroup" aria-label="Fill model" className={styles.choices}>
        {FILL_MODELS.map(([model, label]) => (
          <label key={model}>
            <input
              type="radio"
              name="replay_fill_model"
              checked={picked.fillModel === model}
              onChange={() => onPicked({ ...picked, ...modelChosen(model, picked.fillDelay) })}
            />
            {label}
          </label>
        ))}
      </div>
      <FillDelayField
        fillModel={picked.fillModel}
        fillDelay={picked.fillDelay}
        onChange={(change) => onPicked({ ...picked, ...change })}
      />
      <label>
        Capital, ₹
        <input
          value={picked.capital}
          inputMode="decimal"
          onChange={(event) => onPicked({ ...picked, capital: event.target.value })}
        />
      </label>
      {badCapital && <p className={styles.problem}>Capital must be a sum of rupees</p>}
      <Choose
        label="Brokerage plan"
        value={picked.plan}
        options={planChoices(covering.rows)}
        onChange={(plan) => onPicked({ ...picked, plan })}
      />
      <Covered choice={choice} range={range} />
    </>
  )
}

function StrategyOption({ row, underlying }: { row: StrategyRow; underlying: string }) {
  return (
    <option value={row.id} disabled={!tradesIt(row.underlyings, underlying)}>
      {`${row.name} (${row.underlyings.join(', ')})`}
    </option>
  )
}

export function StrategyPicker({
  choice,
  fromRun,
  underlying,
  date,
}: {
  choice: StrategyChoice
  fromRun: boolean
  underlying: string
  date: string
}) {
  const { strategies, picked, onPicked, held } = choice
  const rows = strategies.data?.items ?? []
  const range = date === '' ? null : { from: date, to: date }
  if (fromRun) {
    return <RunNote choice={choice} range={range} />
  }
  return (
    <fieldset disabled={held} className={styles.picker}>
      <legend>Strategy</legend>
      <label>
        Strategy
        <select
          value={picked.strategy}
          onChange={(event) => onPicked({ ...picked, strategy: event.target.value, version: null })}
        >
          <option value="">none, only watch the day</option>
          {rows.map((each) => (
            <StrategyOption key={each.id} row={each} underlying={underlying} />
          ))}
        </select>
      </label>
      {rows.some((each) => !tradesIt(each.underlyings, underlying)) && (
        <p className={styles.note}>A strategy that does not trade {underlying} cannot be attached to this day.</p>
      )}
      {picked.strategy !== '' && !held && <PickedDetails choice={choice} range={range} />}
      {held && <p className={styles.note}>{heldText(choice)}</p>}
      <ReadFailure what="The strategies" query={strategies} alone={problemsOf} />
    </fieldset>
  )
}

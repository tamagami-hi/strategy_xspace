import type { Range } from '../../api/queries/strategies'
import type { PlanRow } from '../../api/types'
import type { RunFillModel } from '../../api/types/runs'
import { Choose, Text } from '../../builder/fields'
import styles from '../../styles/runs.module.css'
import layout from '../../styles/setup.module.css'
import { type ChoiceShown, CandleFields, DataChoiceField } from './DataFields'
import { readsMinutes, readsSeconds } from './dataChoice'
import { FillDelayField } from './FillDelayField'
import { PlanCover } from './PlanCover'
import { planChoices } from './planCover'
import { type RunForm, capitalOf, modelChosen } from './setup'
import { SetupSection } from './SetupSection'
import { SETUP_TITLES, setupId } from './setupSections'

const FILL_MODELS: [RunFillModel, string, string][] = [
  [
    'next_touch',
    "next second's bid or ask",
    'Decided at one second, filled at the next captured second: a buy at the ask, a sale at the bid.',
  ],
  ['same_touch', "the same second's bid or ask, optimistic", "Filled at the decision second's bid or ask: no latency."],
  [
    'ltp',
    "the second's last traded price, the most optimistic",
    "Filled at the decision second's last traded price: it ignores the spread.",
  ],
]

interface Props {
  form: RunForm
  onChange: (change: Partial<RunForm>) => void
}

function FillModels({ form, onChange }: Props) {
  return (
    <div role="radiogroup" aria-label="Fill model" className={layout.cards}>
      {FILL_MODELS.map(([model, label, explained]) => (
        <div key={model}>
          <label>
            <input
              type="radio"
              name="fill_model"
              aria-describedby={`fill-${model}`}
              checked={form.fillModel === model}
              onChange={() => onChange(modelChosen(model, form.fillDelay))}
            />
            {label}
          </label>
          <p id={`fill-${model}`}>{explained}</p>
        </div>
      ))}
    </div>
  )
}

interface Covering {
  kinds: string[]
  range: Range | null
}

export function RunFields({
  form,
  onChange,
  plans,
  namePlaceholder,
  choice,
  covering = { kinds: [], range: null },
}: Props & { plans: PlanRow[]; namePlaceholder: string; choice: ChoiceShown; covering?: Covering }) {
  const capital = capitalOf(form.capital)
  const choices = planChoices(plans)
  return (
    <SetupSection title={SETUP_TITLES.run} id={setupId('run')}>
      <label>
        Run name
        <input
          className={layout.words}
          value={form.name}
          placeholder={namePlaceholder}
          onChange={(event) => onChange({ name: event.target.value })}
        />
      </label>
      <DataChoiceField choice={choice} onChange={onChange} />
      {(readsMinutes(choice.data) || (choice.fills && choice.data === 'seconds')) && (
        <CandleFields form={form} onChange={onChange} choice={choice} />
      )}
      {(readsSeconds(choice.data) || choice.fills) && (
        <div className={layout.field}>
          <p className={layout.legend} aria-hidden="true">
            Fill model
          </p>
          <FillModels form={form} onChange={onChange} />
        </div>
      )}
      <div className={layout.fields}>
        {(readsSeconds(choice.data) || choice.fills) && <FillDelayField fillModel={form.fillModel} fillDelay={form.fillDelay} onChange={onChange} />}
        <div className={layout.field}>
          <Text label="Capital, ₹" value={form.capital} onChange={(text) => onChange({ capital: text })} />
          {form.capital.trim() === '' && <p className={styles.note}>No capital: P&L-only metrics</p>}
          {capital.problem && <p className={styles.problem}>{capital.problem}</p>}
        </div>
      </div>
      <div className={layout.plan}>
        <Choose label="Brokerage plan" value={form.plan} options={choices} onChange={(plan) => onChange({ plan })} />
        <PlanCover plans={plans} chosen={form.plan} kinds={covering.kinds} range={covering.range} />
      </div>
    </SetupSection>
  )
}

import type { Range } from '../../api/queries/strategies'
import type { PlanRow } from '../../api/types'
import type { DataMode, RunFillModel } from '../../api/types/runs'
import { Choose, Text } from '../../builder/fields'
import styles from '../../styles/runs.module.css'
import layout from '../../styles/setup.module.css'
import { FillDelayField } from './FillDelayField'
import { PlanCover } from './PlanCover'
import { type RunForm, capitalOf, modelChosen } from './setup'
import { SetupSection } from './SetupSection'
import { SETUP_TITLES, setupId } from './setupSections'

const NO_CANDLES = 'no candle data yet'
const MODES: [DataMode, string][] = [
  ['per_second', 'per second'],
  ['ohlc', 'ohlc'],
  ['hybrid', 'hybrid'],
]
const TIMEFRAMES = ['1m', '3m', '5m', '10m', '15m', '30m', '60m', '1d'].map((each) => [each, each] as const)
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
const BAR_FILL: RunFillModel = 'next_bar_open'

function DataModes({ form, onChange, candles }: Props) {
  return (
    <div role="radiogroup" aria-label="Data mode" className={layout.pills}>
      {MODES.map(([mode, label]) => {
        const waits = mode !== 'per_second' && !candles
        return (
          <label key={mode}>
            <input
              type="radio"
              name="data_mode"
              checked={form.dataMode === mode}
              disabled={waits}
              onChange={() => onChange({ dataMode: mode })}
            />
            {waits ? `${label}: ${NO_CANDLES}` : label}
          </label>
        )
      })}
    </div>
  )
}

function FillModels({ form, onChange, candles }: Props) {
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
      <div>
        <label>
          <input
            type="radio"
            name="fill_model"
            aria-describedby={`fill-${BAR_FILL}`}
            checked={form.fillModel === BAR_FILL}
            disabled={form.dataMode === 'per_second'}
            onChange={() => onChange({ fillModel: BAR_FILL })}
          />
          {candles ? BAR_FILL : `${BAR_FILL}: ${NO_CANDLES}`}
        </label>
        <p id={`fill-${BAR_FILL}`}>Filled at the next bar's open, in OHLC mode.</p>
      </div>
    </div>
  )
}

interface Props {
  form: RunForm
  onChange: (change: Partial<RunForm>) => void
  candles: boolean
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
  candles = false,
  covering = { kinds: [], range: null },
}: Omit<Props, 'candles'> & { plans: PlanRow[]; namePlaceholder: string; candles?: boolean; covering?: Covering }) {
  const capital = capitalOf(form.capital)
  const choices = [
    ['', 'none (excl. brokerage)'] as const,
    ...plans.map((row) => [String(row.id), `${row.name}, ${row.instrument_kind}, from ${row.effective_from}`] as const),
  ]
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
      <div className={layout.field}>
        <p className={layout.legend} aria-hidden="true">
          Data mode
        </p>
        <DataModes form={form} onChange={onChange} candles={candles} />
      </div>
      {form.dataMode !== 'per_second' && (
        <Choose
          label="Bar timeframe"
          value={form.barTimeframe}
          options={[['', 'choose one'], ...TIMEFRAMES]}
          onChange={(barTimeframe) => onChange({ barTimeframe })}
        />
      )}
      <div className={layout.field}>
        <p className={layout.legend} aria-hidden="true">
          Fill model
        </p>
        <FillModels form={form} onChange={onChange} candles={candles} />
      </div>
      <div className={layout.fields}>
        <FillDelayField fillModel={form.fillModel} fillDelay={form.fillDelay} onChange={onChange} />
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

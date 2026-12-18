import type { FillModel } from '../../api/types'
import type { RunFillModel } from '../../api/types/runs'
import layout from '../../styles/setup.module.css'
import { FillDelayField } from './FillDelayField'
import { modelChosen } from './setup'

const FILL_MODELS: [FillModel, string, string][] = [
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

export interface FillChoice {
  fillModel: RunFillModel
  fillDelay: string
}

interface Props {
  fill: FillChoice
  onChange: (change: { fillModel: FillModel; fillDelay: string }) => void
  name?: string
}

function FillModels({ fill, onChange, name = 'fill_model' }: Props) {
  return (
    <div role="radiogroup" aria-label="Fill model" className={layout.cards}>
      {FILL_MODELS.map(([model, label, explained]) => (
        <div key={model}>
          <label>
            <input
              type="radio"
              name={name}
              aria-describedby={`${name}-${model}`}
              checked={fill.fillModel === model}
              onChange={() => onChange(modelChosen(model, fill.fillDelay))}
            />
            {label}
          </label>
          <p id={`${name}-${model}`}>{explained}</p>
        </div>
      ))}
    </div>
  )
}

export function FillFields(props: Props) {
  const { fill, onChange } = props
  return (
    <>
      <div className={layout.field}>
        <p className={layout.legend} aria-hidden="true">
          Fill model
        </p>
        <FillModels {...props} />
      </div>
      <div className={layout.fields}>
        <FillDelayField fillModel={fill.fillModel} fillDelay={fill.fillDelay} onChange={onChange} />
      </div>
    </>
  )
}

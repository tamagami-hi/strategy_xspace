import { useNavigate } from '@tanstack/react-router'
import { useState } from 'react'
import { usePlanChoices, useVersion } from '../../api/queries/runs'
import { useSpendHoldout } from '../../api/queries/strategies'
import type { FillModel, SpecialSessions } from '../../api/types'
import type { Holdout, StrategyFull } from '../../api/types/strategies'
import { Refusal } from '../../builder/DocumentParts'
import { paise } from '../../builder/draft'
import { Choose, Text } from '../../builder/fields'
import styles from '../../styles/builder.module.css'
import layout from '../../styles/setup.module.css'
import { FillDelayField } from '../runs/FillDelayField'
import { PlanCover } from '../runs/PlanCover'
import { kindsTraded } from '../runs/planCover'
import { delayOf, modelChosen, specialChosen } from '../runs/setup'
import { SPECIAL_NOTE, SpecialSessionsField } from '../runs/SpecialSessionsField'
import { Confirm } from './Confirm'
import { ReadFailure } from '../../components/ReadFailure'

const FILL_MODELS = [
  ['next_touch', "next second's bid or ask"],
  ['same_touch', "the same second's bid or ask, optimistic"],
  ['ltp', "the second's last traded price, the most optimistic"],
] as const
const OWN_FILL: { fillModel: FillModel; fillDelay: string } = { fillModel: 'next_touch', fillDelay: '1' }

export function SpendHoldout({ detail, holdout, version }: { detail: StrategyFull; holdout: Holdout; version: number }) {
  const spend = useSpendHoldout(detail.id, holdout.holdout_id)
  const plans = usePlanChoices()
  const navigate = useNavigate()
  const [name, setName] = useState('')
  const [chosen, setChosen] = useState(String(version))
  const [fill, setFill] = useState(OWN_FILL)
  const [capital, setCapital] = useState('')
  const [plan, setPlan] = useState('')
  const [untrusted, setUntrusted] = useState(false)
  const [special, setSpecial] = useState<SpecialSessions>('include')
  const capitalPaise = paise(capital)
  const delay = delayOf(fill)
  const range = `${holdout.from_date} to ${holdout.to_date}`
  const versions = detail.versions.map(({ version: each }) => [String(each), `version ${each}`] as const)
  const planOptions = (plans.data?.items ?? []).map((each) => [String(each.id), each.name] as const)
  const legs = useVersion(detail.id, plan === '' ? undefined : Number(chosen))
  const covering = { from: holdout.from_date, to: holdout.to_date }
  const run = () => ({
    strategy_version: Number(chosen),
    name: name.trim() || `${detail.name}, hold-out ${range}`,
    data_mode: 'per_second' as const,
    bar_timeframe: null,
    fill_model: fill.fillModel,
    fill_delay_seconds: delay.seconds,
    capital_paise: typeof capitalPaise === 'number' ? capitalPaise : null,
    brokerage_plan_id: plan === '' ? null : Number(plan),
    include_untrusted_days: untrusted,
    ...specialChosen(special),
  })
  return (
    <>
      <ReadFailure what="The brokerage plans" query={plans} />
      <div className={layout.fields}>
        <label>
          Run name
          <input className={layout.words} value={name} onChange={(event) => setName(event.target.value)} />
        </label>
        <Choose label="Version" value={chosen} options={versions} onChange={setChosen} />
        <Text label="Capital, ₹" value={capital} onChange={setCapital} />
        {planOptions.length > 0 && (
          <Choose label="Brokerage plan" value={plan} options={[['', 'none: excl. brokerage'], ...planOptions]} onChange={setPlan} />
        )}
      </div>
      <ReadFailure what="The legs of the version" query={legs} />
      <PlanCover
        plans={plans.data?.items ?? []}
        chosen={plan}
        kinds={legs.data ? kindsTraded(legs.data.spec) : []}
        range={covering}
      />
      <div className={layout.field}>
        <p className={layout.legend} aria-hidden="true">
          Fill model
        </p>
        <div role="radiogroup" aria-label="Fill model" className={layout.pills}>
          {FILL_MODELS.map(([model, label]) => (
            <label key={model}>
              <input
                type="radio"
                name="holdout_fill_model"
                checked={fill.fillModel === model}
                onChange={() => setFill(modelChosen(model, fill.fillDelay))}
              />
              {label}
            </label>
          ))}
        </div>
      </div>
      <div className={layout.fields}>
        <FillDelayField fillModel={fill.fillModel} fillDelay={fill.fillDelay} onChange={setFill} />
      </div>
      <label>
        <input type="checkbox" checked={untrusted} onChange={(event) => setUntrusted(event.target.checked)} />
        Include days whose strike axis may be wrong
      </label>
      <div className={layout.fields}>
        <SpecialSessionsField value={special} onChange={setSpecial} />
      </div>
      <p className={styles.note}>{SPECIAL_NOTE}</p>
      <p className={styles.note}>One run over {range}, per second. OHLC and hybrid: no candle data yet.</p>
      <Confirm
        action="Spend the hold-out"
        question={`Spend ${range} on this one run? It cannot be undone.`}
        yes="Yes, spend it"
        disabled={typeof capitalPaise === 'string' || delay.problem !== null || spend.isPending}
        onYes={() =>
          spend.mutate(run(), { onSuccess: ({ run_id: id }) => navigate({ to: '/runs/$id', params: { id } }) })
        }
      />
      <Refusal error={spend.error} />
    </>
  )
}

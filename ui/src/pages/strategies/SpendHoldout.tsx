import { useNavigate } from '@tanstack/react-router'
import { useState } from 'react'
import { useCatalogue, usePlanChoices, useVersion } from '../../api/queries/runs'
import { useSpendHoldout } from '../../api/queries/strategies'
import type { FillModel, SpecialSessions } from '../../api/types'
import type { Holdout, StrategyFull } from '../../api/types/strategies'
import { Refusal } from '../../builder/DocumentParts'
import { paise } from '../../builder/draft'
import { Choose, Text } from '../../builder/fields'
import styles from '../../styles/builder.module.css'
import layout from '../../styles/setup.module.css'
import { CandleFields, DataChoiceField } from '../runs/DataFields'
import {
  type CandleForm,
  type DataChoice,
  EMPTY_CANDLES,
  candleProblems,
  candlesUntouched,
  chosenData,
  dataOffer,
  fillsOther,
  readsMinutes,
} from '../runs/dataChoice'
import { FillDelayField } from '../runs/FillDelayField'
import { PlanCover } from '../runs/PlanCover'
import { kindsTraded } from '../runs/planCover'
import { firstOf, minutesOf } from '../runs/runBodies'
import { backing, delayOf, modelChosen, specialChosen } from '../runs/setup'
import { SPECIAL_NOTE, SpecialSessionsField } from '../runs/SpecialSessionsField'
import { Confirm } from './Confirm'
import { ReadFailure } from '../../components/ReadFailure'

const FILL_MODELS = [
  ['next_touch', "next second's bid or ask"],
  ['same_touch', "the same second's bid or ask, optimistic"],
  ['ltp', "the second's last traded price, the most optimistic"],
] as const

interface Fill {
  fillModel: FillModel
  fillDelay: string
}

const OWN_FILL: Fill = { fillModel: 'next_touch', fillDelay: '1' }

function SecondsFill({ fill, onChange }: { fill: Fill; onChange: (fill: Fill) => void }) {
  return (
    <>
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
                onChange={() => onChange(modelChosen(model, fill.fillDelay))}
              />
              {label}
            </label>
          ))}
        </div>
      </div>
      <div className={layout.fields}>
        <FillDelayField fillModel={fill.fillModel} fillDelay={fill.fillDelay} onChange={onChange} />
      </div>
    </>
  )
}

function walkedOn(data: DataChoice | null, fills: boolean, secondsFirst: boolean) {
  if (data === 'minutes') {
    return fills ? 'on minute candles where they hold a day, and per second on the days only the archive holds' : 'on minute candles'
  }
  return secondsFirst ? 'per second where the archive holds a day, and on minute candles on the days only they hold' : 'per second'
}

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
  const [candles, setCandles] = useState<CandleForm>(EMPTY_CANDLES)
  const capitalPaise = paise(capital)
  const delay = delayOf(fill)
  const range = `${holdout.from_date} to ${holdout.to_date}`
  const versions = detail.versions.map(({ version: each }) => [String(each), `version ${each}`] as const)
  const planOptions = (plans.data?.items ?? []).map((each) => [String(each.id), each.name] as const)
  const legs = useVersion(detail.id, Number(chosen))
  const covering = { from: holdout.from_date, to: holdout.to_date }
  const catalogue = useCatalogue(covering, untrusted)
  const found = backing(catalogue.data, legs.data?.spec)
  const offer = dataOffer(catalogue.data, legs.data?.spec, found)
  const oneMinuteOnly = legs.data?.one_minute_only
  const fills = fillsOther(offer, legs.data?.spec)
  const choice = { offer, data: chosenData(candles.data, offer, false), oneMinuteOnly, withBoth: false, fills }
  const minutes = readsMinutes(choice.data)
  const secondsFirst = fills && choice.data === 'seconds' && !candlesUntouched(candles)
  const candlesAsked = minutes || secondsFirst
  const fillAsked = !minutes || fills
  const wrong =
    choice.data === null ||
    (candlesAsked && candleProblems(candles, oneMinuteOnly).length > 0) ||
    (fillAsked && delay.problem !== null)
  const onCandles = (change: Partial<CandleForm>) => setCandles({ ...candles, ...change })
  const seconds = () => ({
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
  const spendIt = () => {
    const own = seconds()
    const onCandles = minutesOf(own, candles, oneMinuteOnly)
    const run = !candlesAsked ? own : onCandles && (fills ? firstOf(own, onCandles, minutes ? 'minutes' : 'seconds') : onCandles)
    if (run !== null) {
      spend.mutate(run, { onSuccess: ({ run_id: id }) => navigate({ to: '/runs/$id', params: { id } }) })
    }
  }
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
      <ReadFailure what="The data of the hold-out's dates" query={catalogue} />
      <PlanCover
        plans={plans.data?.items ?? []}
        chosen={plan}
        kinds={legs.data ? kindsTraded(legs.data.spec) : []}
        range={covering}
      />
      <DataChoiceField choice={choice} onChange={onCandles} name="holdout_data" />
      {offer.seconds !== null &&
        found.reasons.map((reason) => (
          <p key={reason} className={styles.note}>
            {reason}
          </p>
        ))}
      {(minutes || (fills && choice.data === 'seconds')) && <CandleFields form={candles} onChange={onCandles} choice={choice} />}
      {choice.data !== null && fillAsked && <SecondsFill fill={fill} onChange={setFill} />}
      <label>
        <input type="checkbox" checked={untrusted} onChange={(event) => setUntrusted(event.target.checked)} />
        Include days whose strike axis may be wrong
      </label>
      <div className={layout.fields}>
        <SpecialSessionsField value={special} onChange={setSpecial} />
      </div>
      <p className={styles.note}>{SPECIAL_NOTE}</p>
      <p className={styles.note}>{`One run over ${range}, ${walkedOn(choice.data, fills, secondsFirst)}.`}</p>
      <Confirm
        action="Spend the hold-out"
        question={`Spend ${range} on this one run? It cannot be undone.`}
        yes="Yes, spend it"
        disabled={typeof capitalPaise === 'string' || wrong || spend.isPending}
        onYes={spendIt}
      />
      <Refusal error={spend.error} />
    </>
  )
}

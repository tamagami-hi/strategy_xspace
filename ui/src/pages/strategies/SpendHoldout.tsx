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
import { CandleFields } from '../runs/DataFields'
import { type CandleForm, type DataChoice, EMPTY_CANDLES, candleProblems, chosenData, dataOffer, fillsOther, timeframeOf } from '../runs/dataChoice'
import { candleNote, dataGroups, isHybrid, shows } from '../runs/dataGroups'
import { DataGroups, DataPick } from '../runs/DataSection'
import { FillFields } from '../runs/FillFields'
import { PlanCover } from '../runs/PlanCover'
import { kindsTraded } from '../runs/planCover'
import { CandleFacts, UntrustedDays } from '../runs/RangeFacts'
import { firstOf, minutesOf } from '../runs/runBodies'
import { backing, delayOf, specialChosen } from '../runs/setup'
import { SPECIAL_NOTE, SpecialSessionsField } from '../runs/SpecialSessionsField'
import { SplitNotes } from '../runs/SplitNotes'
import { StandInNotes, standInsMode } from '../runs/StandInNotes'
import { Confirm } from './Confirm'
import { ReadFailure } from '../../components/ReadFailure'

interface Fill {
  fillModel: FillModel
  fillDelay: string
}

const OWN_FILL: Fill = { fillModel: 'next_touch', fillDelay: '1' }

function walkedOn(data: DataChoice | null, hybrid: boolean) {
  if (data === 'minutes') {
    return hybrid ? 'on minute candles where they hold a day, and per second on the days only the archive holds' : 'on minute candles'
  }
  return hybrid ? 'per second where the archive holds a day, and on minute candles on the days only they hold' : 'per second'
}

export function SpendHoldout({ detail, holdout, version }: { detail: StrategyFull; holdout: Holdout; version: number }) {
  const spend = useSpendHoldout(holdout.holdout_id)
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
  const hybrid = isHybrid(choice.data, fills, candles.otherDays)
  const groups = dataGroups(choice.data, hybrid)
  const minutes = choice.data === 'minutes'
  const wrong =
    choice.data === null ||
    (shows(groups, 'minutes') && candleProblems(candles, oneMinuteOnly).length > 0) ||
    (shows(groups, 'seconds') && delay.problem !== null)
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
    const run = choice.data === 'seconds' && !hybrid ? own : onCandles && (hybrid ? firstOf(own, onCandles, minutes ? 'minutes' : 'seconds') : onCandles)
    if (run !== null) {
      spend.mutateAsync(run).then(
        ({ run_id: id }) => navigate({ to: '/runs/$id', params: { id } }),
        () => undefined,
      )
    }
  }
  const spec = legs.data?.spec
  const untrustedDays = (
    <UntrustedDays days={found.untrustedDays ?? []} includeUntrusted={untrusted} onInclude={setUntrusted} />
  )
  return (
    <>
      <ReadFailure what="The brokerage plans" query={plans} />
      <ReadFailure what="The legs of the version" query={legs} />
      <ReadFailure what="The data of the hold-out's dates" query={catalogue} />
      <DataPick
        choice={choice}
        otherDays={candles.otherDays}
        onChange={onCandles}
        name="holdout_data"
        aside={offer.seconds !== null && untrustedDays}
      />
      {offer.seconds !== null &&
        found.reasons.map((reason) => (
          <p key={reason} className={styles.note}>
            {reason}
          </p>
        ))}
      <DataGroups
        groups={groups}
        sectioned={false}
        seconds={
          <>
            {untrustedDays}
            <FillFields fill={fill} onChange={(change) => setFill({ ...fill, ...change })} name="holdout_fill_model" />
          </>
        }
        minutes={
          <>
            {spec && <CandleFacts spec={spec} range={covering} timeframe={timeframeOf(candles, oneMinuteOnly)} />}
            <CandleFields form={candles} onChange={onCandles} choice={choice} note={candleNote(choice.data)} />
          </>
        }
      />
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
      <SplitNotes version={legs.data} range={covering} includeUntrusted={untrusted} />
      <StandInNotes
        strategy={detail.id}
        version={Number(chosen)}
        range={covering}
        mode={standInsMode(choice.data, hybrid)}
        timeframe={timeframeOf(candles, oneMinuteOnly)}
        includeUntrusted={untrusted}
      />
      <PlanCover plans={plans.data?.items ?? []} chosen={plan} kinds={spec ? kindsTraded(spec) : []} range={covering} />
      <div className={layout.fields}>
        <SpecialSessionsField value={special} onChange={setSpecial} />
      </div>
      <p className={styles.note}>{SPECIAL_NOTE}</p>
      <p className={styles.note}>{`One run over ${range}, ${walkedOn(choice.data, hybrid)}.`}</p>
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

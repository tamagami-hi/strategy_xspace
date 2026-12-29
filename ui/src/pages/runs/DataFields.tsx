import { Choose, Text } from '../../builder/fields'
import styles from '../../styles/runs.module.css'
import layout from '../../styles/setup.module.css'
import {
  CANDLE_DELTAS,
  CANDLE_ENTRY_IVS,
  CANDLE_IVS,
  CANDLE_PATHS,
  type CandleForm,
  type DataChoice,
  type DataOffer,
  bothWhyNot,
  coarseRefused,
  slippageOf,
  timeframeOf,
  timeframesFor,
} from './dataChoice'
import { CANDLE_SETTINGS, FYERS_ENTRY_IV_WARNING, FYERS_IV_WARNING, NOT_CHOSEN } from './candleWords'
import { MINUTES_FILL } from './dataGroups'
import { SetupWarning } from './SetupSection'

export interface ChoiceShown {
  offer: DataOffer
  data: DataChoice | null
  oneMinuteOnly: string | null | undefined
  withBoth: boolean
  fills?: boolean
}

interface Props {
  form: CandleForm
  onChange: (change: Partial<CandleForm>) => void
  choice: ChoiceShown
  name?: string
  note?: string
}

const LABELS: Record<DataChoice, string> = {
  seconds: 'Seconds: the archive, per second',
  minutes: 'Minutes: FYERS candles',
  both: 'Both, side by side',
}

const BOTH_NOTE =
  'Both queues a seconds run and a minutes run of this version over this range, each on its own data only, and opens them together in Compare, which names the days only one holds.'

function whyNot(data: DataChoice, offer: DataOffer) {
  return { seconds: offer.seconds, minutes: offer.minutes, both: bothWhyNot(offer) }[data]
}

export function DataChoiceField({ choice, onChange, name = 'data_choice' }: Omit<Props, 'form' | 'note'>) {
  const shown: DataChoice[] = choice.withBoth ? ['seconds', 'minutes', 'both'] : ['seconds', 'minutes']
  return (
    <div className={layout.field}>
      <p className={layout.legend} aria-hidden="true">
        Data
      </p>
      <div role="radiogroup" aria-label="Data" className={layout.pills}>
        {shown.map((data) => {
          const why = whyNot(data, choice.offer)
          return (
            <label key={data}>
              <input
                type="radio"
                name={name}
                checked={choice.data === data}
                disabled={why !== null}
                onChange={() => onChange({ data, otherDays: false })}
              />
              {why === null ? LABELS[data] : `${LABELS[data]}: ${why}`}
            </label>
          )
        })}
      </div>
      {choice.data === 'both' && <p className={styles.note}>{BOTH_NOTE}</p>}
    </div>
  )
}

export function CandleFields({ form, onChange, choice, note = MINUTES_FILL }: Omit<Props, 'name'>) {
  const refused = coarseRefused(choice.oneMinuteOnly)
  const slippage = form.candleSlippage.trim() !== '' && slippageOf(form.candleSlippage) === null
  return (
    <div className={layout.field} role="group" aria-label="The candles">
      <div className={layout.fields}>
        <Choose
          label="Bar timeframe"
          value={timeframeOf(form, choice.oneMinuteOnly)}
          options={[['', 'choose one'], ...timeframesFor(choice.oneMinuteOnly).map((each) => [each, each] as const)]}
          onChange={(barTimeframe) => onChange({ barTimeframe })}
        />
        <Choose
          label="Candle path"
          value={form.candlePath}
          options={[['', 'choose one'], ...CANDLE_PATHS]}
          onChange={(candlePath) => onChange({ candlePath: candlePath as CandleForm['candlePath'] })}
        />
        <Text label="Candle slippage, paise" value={form.candleSlippage} onChange={(candleSlippage) => onChange({ candleSlippage })} />
        <Choose
          label="IV form"
          value={form.candleIv}
          options={[['', 'choose one'], ...CANDLE_IVS]}
          onChange={(candleIv) => onChange({ candleIv: candleIv as CandleForm['candleIv'] })}
        />
        <Choose
          label="Delta"
          value={form.candleDelta}
          options={CANDLE_DELTAS}
          onChange={(candleDelta) => onChange({ candleDelta })}
        />
        <Choose
          label="IV kept at each entry"
          value={form.candleEntryIv}
          options={CANDLE_ENTRY_IVS}
          onChange={(candleEntryIv) => onChange({ candleEntryIv })}
        />
      </div>
      {refused && <p className={styles.note}>{refused}</p>}
      {form.candleIv === 'fyers' && <SetupWarning>{FYERS_IV_WARNING}</SetupWarning>}
      {form.candleEntryIv === 'fyers' && <SetupWarning>{FYERS_ENTRY_IV_WARNING}</SetupWarning>}
      <dl aria-label="What each candle setting changes" className={layout.changes}>
        {CANDLE_SETTINGS.map(([name, changes]) => (
          <div key={name}>
            <dt>{name}</dt>
            <dd>{changes}</dd>
          </div>
        ))}
      </dl>
      <p className={styles.note}>{NOT_CHOSEN}</p>
      {slippage && <p className={styles.problem}>The candle slippage is a whole number of paise, 0 or more</p>}
      <p className={styles.note}>{note}</p>
    </div>
  )
}

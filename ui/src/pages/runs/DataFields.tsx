import { Choose, Text } from '../../builder/fields'
import styles from '../../styles/runs.module.css'
import layout from '../../styles/setup.module.css'
import {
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
}

const LABELS: Record<DataChoice, string> = {
  seconds: 'Seconds: the archive, per second',
  minutes: 'Minutes: FYERS candles',
  both: 'Both, side by side',
}

const BOTH_NOTE =
  'Both queues a seconds run and a minutes run of this version over this range, each on its own data only, and opens them together in Compare, which names the days only one holds.'
const FIRST_NOTE: Partial<Record<DataChoice, string>> = {
  seconds: 'Seconds come first: each day runs per second where the archive holds it, and on the candles below on the days only they hold.',
  minutes: 'Minutes come first: each day runs on the candles where they hold it, and per second, by the fill model below, on the days only the archive holds.',
}
export const FALLBACK_NOTE =
  'The days only the candles hold run on these, at the next bar’s open. Leave every field empty to leave those days out instead; none is chosen for you.'

function whyNot(data: DataChoice, offer: DataOffer) {
  return { seconds: offer.seconds, minutes: offer.minutes, both: bothWhyNot(offer) }[data]
}

export function DataChoiceField({ choice, onChange, name = 'data_choice' }: Omit<Props, 'form'>) {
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
                onChange={() => onChange({ data })}
              />
              {why === null ? LABELS[data] : `${LABELS[data]}: ${why}`}
            </label>
          )
        })}
      </div>
      {choice.data === 'both' && <p className={styles.note}>{BOTH_NOTE}</p>}
      {choice.fills && choice.data !== null && FIRST_NOTE[choice.data] && <p className={styles.note}>{FIRST_NOTE[choice.data]}</p>}
    </div>
  )
}

export function CandleFields({ form, onChange, choice }: Omit<Props, 'name'>) {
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
      </div>
      {refused && <p className={styles.note}>{refused}</p>}
      <p className={styles.note}>
        The path orders each minute's high and low; the slippage moves every fill against the trader, per unit; the IV form is the one atm_iv takes. None is chosen for you.
      </p>
      {slippage && <p className={styles.problem}>The candle slippage is a whole number of paise, 0 or more</p>}
      {form.data === 'seconds' ? (
        <p className={styles.note}>{FALLBACK_NOTE}</p>
      ) : (
        <p className={styles.note}>The minutes run fills at the next bar's open (next_bar_open).</p>
      )}
    </div>
  )
}

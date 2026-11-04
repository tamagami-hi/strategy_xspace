import { useNavigate, useSearch } from '@tanstack/react-router'
import { useEffect, useState } from 'react'
import { ApiError } from '../../api/client'
import { useMe } from '../../api/queries/admin'
import { useCreateRun, usePlanChoices, useStrategy, useVersion } from '../../api/queries/runs'
import { useMarketStatus } from '../../api/queries/session'
import { useUnderlyings } from '../../api/queries/strategies'
import type { Catalogue, FillModel, NewRun, Problem } from '../../api/types'
import { paise } from '../../builder/draft'
import { istTime } from '../../format/time'
import styles from '../../styles/builder.module.css'
import { filtersText, slippageText } from './baseView'

const FILL_MODELS: [FillModel, string][] = [
  ['next_touch', "next second's bid or ask"],
  ['same_touch', "the same second's bid or ask, optimistic"],
  ['ltp', "the second's last traded price, the most optimistic"],
]

export function optionsOf(catalogue: Catalogue | undefined, underlying: string | undefined) {
  const entry = catalogue?.underlyings.find((each) => each.name === underlying)
  const options = entry?.instruments.find((each) => each.instrument === 'options')
  const reasons = [...(entry?.reasons ?? []), ...(options?.reasons ?? [])].map((reason) => reason.message)
  if (entry === undefined && catalogue !== undefined) {
    reasons.push(`the archive holds no index named ${underlying}`)
  }
  return { entry, options, reasons: [...new Set(reasons)], backtestable: options?.backtestable === true }
}

function messages(error: Error | null) {
  const details: Problem[] = error instanceof ApiError ? error.details : []
  return details.map((detail) => (detail.path ? `${detail.path}: ${detail.message ?? detail.problem}` : detail.message))
}

export function RunSetupPage() {
  const search = useSearch({ from: '/signed/runs/new' })
  const strategy = useStrategy(search.strategy)
  const version = useVersion(search.strategy, search.version ?? strategy.data?.latest_version)
  const spec = version.data?.spec
  const everything = useUnderlyings()
  const whole = optionsOf(everything.data, spec?.underlying.name)
  const [range, setRange] = useState<{ from: string; to: string } | null>(null)
  useEffect(() => {
    if (range === null && whole.options?.first_date && whole.options.last_date) {
      setRange({ from: whole.options.first_date, to: whole.options.last_date })
    }
  }, [range, whole.options?.first_date, whole.options?.last_date])
  const asked = useUnderlyings(range ?? undefined)
  const found = optionsOf(range ? asked.data : undefined, spec?.underlying.name)
  const me = useMe()
  const plans = usePlanChoices(me.data?.user.role === 'admin')
  const market = useMarketStatus(true)
  const create = useCreateRun()
  const navigate = useNavigate()
  const [name, setName] = useState('')
  const [capital, setCapital] = useState('')
  const [plan, setPlan] = useState('')
  const [untrusted, setUntrusted] = useState(false)
  const [fillModel, setFillModel] = useState<FillModel>('next_touch')
  if (!spec || !strategy.data || version.data === undefined) {
    return <p className={styles.note}>Reading the strategy…</p>
  }
  const capitalPaise = paise(capital)
  const ready = range !== null && found.backtestable && typeof capitalPaise !== 'string'
  function start() {
    if (!range || !version.data || !strategy.data) {
      return
    }
    const run: NewRun = {
      strategy_id: strategy.data.id,
      strategy_version: version.data.version,
      name: name.trim() || `${strategy.data.name}, ${range.from} to ${range.to}`,
      date_from: range.from,
      date_to: range.to,
      data_mode: 'per_second',
      bar_timeframe: null,
      fill_model: fillModel,
      capital_paise: typeof capitalPaise === 'number' ? capitalPaise : null,
      brokerage_plan_id: plan === '' ? null : Number(plan),
      include_untrusted_days: untrusted,
    }
    create.mutate(run, { onSuccess: () => navigate({ to: '/jobs' }) })
  }
  const closes = market.data?.session_open && market.data.closes_ts !== null ? istTime(market.data.closes_ts) : null
  const untrustedDays = (range ? asked.data : everything.data)?.underlyings.find(
    (each) => each.name === spec.underlying.name,
  )?.untrusted_days
  return (
    <section className={styles.page} aria-label="Run setup">
      <h2>
        Run {strategy.data.name}, version {version.data.version}
      </h2>
      <fieldset className={styles.section}>
        <legend>The range</legend>
        <label>
          From
          <input type="date" value={range?.from ?? ''} onChange={(event) => setRange({ from: event.target.value, to: range?.to ?? '' })} />
        </label>
        <label>
          To
          <input type="date" value={range?.to ?? ''} onChange={(event) => setRange({ from: range?.from ?? '', to: event.target.value })} />
        </label>
        {found.options && (
          <p className={styles.note}>
            {spec.underlying.name} options: {found.options.days} days in the range, {found.options.trusted_days ?? 0} with a trusted axis
          </p>
        )}
        {untrustedDays && untrustedDays.length > 0 && (
          <>
            <p className={styles.note}>Left out, their strike axis may be wrong (row 28): {untrustedDays.join(', ')}</p>
            <label>
              <input type="checkbox" checked={untrusted} onChange={(event) => setUntrusted(event.target.checked)} />
              Include them
            </label>
          </>
        )}
      </fieldset>
      <fieldset className={styles.section}>
        <legend>The run</legend>
        <label>
          Run name
          <input value={name} placeholder={`${strategy.data.name}, ${range?.from ?? ''} to ${range?.to ?? ''}`} onChange={(event) => setName(event.target.value)} />
        </label>
        <div role="radiogroup" aria-label="Data mode" className={styles.row}>
          <label>
            <input type="radio" name="data_mode" checked readOnly />
            per second
          </label>
          {['ohlc', 'hybrid'].map((mode) => (
            <label key={mode}>
              <input type="radio" name="data_mode" disabled />
              {mode}: no candle data yet
            </label>
          ))}
        </div>
        <div role="radiogroup" aria-label="Fill model" className={styles.row}>
          {FILL_MODELS.map(([model, label]) => (
            <label key={model}>
              <input type="radio" name="fill_model" checked={fillModel === model} onChange={() => setFillModel(model)} />
              {label}
            </label>
          ))}
          <label>
            <input type="radio" name="fill_model" disabled />
            next_bar_open: no candle data yet
          </label>
        </div>
        <label>
          Capital, ₹
          <input value={capital} inputMode="decimal" onChange={(event) => setCapital(event.target.value)} />
        </label>
        <p className={styles.note}>{capital.trim() === '' ? 'No capital: P&L-only metrics' : ''}</p>
        <label>
          Brokerage plan
          <select value={plan} onChange={(event) => setPlan(event.target.value)}>
            <option value="">none (excl. brokerage)</option>
            {(plans.data?.items ?? []).map((row) => (
              <option key={row.id} value={row.id}>
                {row.name}, {row.instrument_kind}, from {row.effective_from}
              </option>
            ))}
          </select>
        </label>
      </fieldset>
      <fieldset className={styles.section}>
        <legend>The base view</legend>
        <p>
          {filtersText(spec.filters)}; {slippageText(spec.slippage.pct_of_premium)}
        </p>
        <p className={styles.note}>Applied after the run, and changeable on the result.</p>
      </fieldset>
      {range && !found.backtestable && (
        <ul className={styles.reasons} aria-label="Why the range cannot be backtested">
          {found.reasons.map((reason) => (
            <li key={reason}>{reason}</li>
          ))}
        </ul>
      )}
      <div className={styles.actions}>
        <button type="button" onClick={start} disabled={!ready || create.isPending}>
          Start
        </button>
        {closes && <span className={styles.note}>The market is open: the run starts after the close, {closes}</span>}
      </div>
      {create.error && (
        <div role="alert" className={styles.problem}>
          <p>{create.error.message}</p>
          <ul>
            {messages(create.error).map((text) => (
              <li key={text}>{text}</li>
            ))}
          </ul>
        </div>
      )}
    </section>
  )
}

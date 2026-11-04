import styles from '../styles/builder.module.css'
import { DTES, WEEKDAYS, notDates } from './draft'
import { Chips, Choose, Section, Text } from './fields'
import type { FormProps } from './TimingSection'

const REGIMES = [
  ['vix_bucket', 'VIX bucket', ['low', 'mid', 'high']],
  ['realised_vol_tercile', 'Realised volatility', ['low', 'mid', 'high']],
  ['trend', 'Trend', ['up', 'down', 'flat']],
] as const

function Dte({ draft, update }: Pick<FormProps, 'draft' | 'update'>) {
  return (
    <>
      <Chips label="DTE" all={DTES} chosen={draft.dte} onChange={(dte) => update({ dte })} disabled={draft.dteEvery} />
      <Text
        label="Further DTEs, 7 to 40"
        value={draft.dteMore}
        onChange={(dteMore) => update({ dteMore })}
        disabled={draft.dteEvery}
        path="/filters/dte"
      />
      <div className={styles.row}>
        <button type="button" disabled={draft.dteEvery} onClick={() => update({ dte: [...DTES], dteMore: '' })}>
          0–6
        </button>
        <button type="button" disabled={draft.dteEvery} onClick={() => update({ dte: [0], dteMore: '' })}>
          Expiry day only
        </button>
        <label>
          <input
            type="checkbox"
            checked={draft.dteEvery}
            onChange={(event) => update({ dteEvery: event.target.checked })}
          />
          Every DTE
        </label>
      </div>
    </>
  )
}

function Vix({ draft, update }: Pick<FormProps, 'draft' | 'update'>) {
  return (
    <>
      <Choose
        label="VIX"
        value={draft.vixOp}
        options={[
          ['off', 'off'],
          ['above', 'above'],
          ['below', 'below'],
        ]}
        onChange={(vixOp) => update({ vixOp })}
      />
      {draft.vixOp !== 'off' && (
        <>
          <Text label="India VIX" value={draft.vixValue} onChange={(vixValue) => update({ vixValue })} path="/filters/vix/value_x100" />
          <Choose
            label="VIX read at"
            value={draft.vixAt}
            options={[
              ['entry', 'the entry'],
              ['day_open', "the day's open"],
            ]}
            onChange={(vixAt) => update({ vixAt })}
          />
        </>
      )}
    </>
  )
}

export function FiltersSection({ draft, update, issues }: FormProps) {
  const wrongDates = notDates(draft.excludedDates)
  return (
    <Section title="Filters" prefix="/filters" issues={issues}>
      <p className={styles.note}>
        {draft.holding === 'intraday'
          ? "The run's base view: applied after the run, and changeable on its results without running it again."
          : 'Applied inside the run: changing them means a new version and a new run.'}
      </p>
      <Dte draft={draft} update={update} />
      <Chips label="Weekdays" all={WEEKDAYS} chosen={draft.weekdays} onChange={(weekdays) => update({ weekdays })} />
      <Vix draft={draft} update={update} />
      {REGIMES.map(([regime, label, labels]) => (
        <Chips
          key={regime}
          label={label}
          all={labels}
          chosen={(draft.regimes[regime] ?? []) as (typeof labels)[number][]}
          onChange={(kept) => update({ regimes: { ...draft.regimes, [regime]: kept } })}
        />
      ))}
      <Text
        label="Excluded dates"
        value={draft.excludedDates}
        onChange={(excludedDates) => update({ excludedDates })}
        path="/filters/excluded_dates"
      />
      <p className={styles.note}>Each date as YYYY-MM-DD, separated by commas or spaces.</p>
      {wrongDates.length > 0 && (
        <p className={styles.problem}>{`Not a date: ${wrongDates.join(', ')}. Write each as YYYY-MM-DD.`}</p>
      )}
    </Section>
  )
}

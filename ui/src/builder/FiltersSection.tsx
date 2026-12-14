import { regimeName } from '../format/regimes'
import styles from '../styles/builder.module.css'
import { HelpLine, MoreOptions } from './Disclosure'
import { DTES, type Draft, WEEKDAYS, notDates } from './draft'
import { Chips, Choose, SectionFor, Text } from './fields'
import { said } from './plainParts'
import { moreFilters } from './plainWords'
import type { FormProps } from './TimingSection'

const REGIMES = [
  ['vix_bucket', ['low', 'mid', 'high']],
  ['realised_vol_tercile', ['low', 'mid', 'high']],
  ['trend', ['up', 'down', 'flat']],
] as const

const DTE_BASES = [
  ['calendar', 'calendar days'],
  ['session', 'trading sessions'],
] as const

function Dte({ draft, update }: Pick<FormProps, 'draft' | 'update'>) {
  return (
    <>
      <Chips label="DTE" all={DTES} chosen={draft.dte} onChange={(dte) => update({ dte })} disabled={draft.dteEvery} />
      <Choose
        label="DTE counts"
        value={draft.dteBasis}
        options={DTE_BASES}
        onChange={(dteBasis) => update({ dteBasis })}
        path="/dte_basis"
      />
      <p className={styles.note}>The filter and an expression's dte read it. Trading sessions count the holiday table's sessions to the expiry.</p>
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
          <Text label="India VIX" figure value={draft.vixValue} onChange={(vixValue) => update({ vixValue })} path="/filters/vix/value_x100" />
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

const BASE_VIEW = {
  short: "The run's base view.",
  rest: 'Applied after the run, and changeable on its results without running it again.',
}

const INSIDE_THE_RUN = {
  short: 'Applied inside the run.',
  rest: 'Changing them means a new version and a new run.',
}

function moreSet(draft: Draft) {
  const regimes = Object.values(draft.regimes).some((kept) => kept.length > 0)
  return draft.dteMore.trim() !== '' || regimes || draft.excludedDates.trim() !== ''
}

function furtherDtes({ dteMore, dteEvery }: Draft) {
  return dteEvery || dteMore.trim() === '' ? null : `further DTEs ${dteMore.trim()}`
}

function Regimes({ draft, update }: Pick<FormProps, 'draft' | 'update'>) {
  return REGIMES.map(([regime, labels]) => (
    <Chips
      key={regime}
      label={regimeName(regime)}
      all={labels}
      chosen={(draft.regimes[regime] ?? []) as (typeof labels)[number][]}
      onChange={(kept) => update({ regimes: { ...draft.regimes, [regime]: kept } })}
    />
  ))
}

export function FiltersSection({ draft, update, issues }: FormProps) {
  const wrongDates = notDates(draft.excludedDates)
  const help = draft.holding === 'intraday' ? BASE_VIEW : INSIDE_THE_RUN
  return (
    <SectionFor of="filters" issues={issues}>
      <HelpLine about="when the filters apply" short={help.short} rest={help.rest} />
      <Dte draft={draft} update={update} />
      <Chips label="Weekdays" all={WEEKDAYS} chosen={draft.weekdays} onChange={(weekdays) => update({ weekdays })} />
      <Vix draft={draft} update={update} />
      <MoreOptions holds="further DTEs, regimes, excluded dates" isSet={moreSet(draft)} says={said([furtherDtes(draft), ...moreFilters(draft)])}>
        <Text
          label="Further DTEs, 7 to 40"
          figure
          value={draft.dteMore}
          onChange={(dteMore) => update({ dteMore })}
          disabled={draft.dteEvery}
          path="/filters/dte"
        />
        <Regimes draft={draft} update={update} />
        <Text
          label="Excluded dates"
          figure
          value={draft.excludedDates}
          onChange={(excludedDates) => update({ excludedDates })}
          path="/filters/excluded_dates"
        />
        <p className={styles.note}>Each date as YYYY-MM-DD, separated by commas or spaces.</p>
      </MoreOptions>
      {wrongDates.length > 0 && (
        <p className={styles.problem}>{`Not a date: ${wrongDates.join(', ')}. Write each as YYYY-MM-DD.`}</p>
      )}
    </SectionFor>
  )
}

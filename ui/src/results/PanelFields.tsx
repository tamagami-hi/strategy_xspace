import { useDaily } from '../api/queries/results'
import { useUnderlyings } from '../api/queries/strategies'
import { DTES, WEEKDAYS } from '../builder/draft'
import { Chips, Choose, Text } from '../builder/fields'
import { ReadFailure, failedFirst } from '../components/ReadFailure'
import { regimeName } from '../format/regimes'
import { SpecialSessionsField } from '../pages/runs/SpecialSessionsField'
import styles from '../styles/results.module.css'
import { type PanelState, regimeChoices } from './panelState'

export interface FieldProps {
  state: PanelState
  update: (patch: Partial<PanelState>) => void
}

const CANONICAL_VIX_SOURCE = 'NIFTY'

export function SlippageFields({ state, update }: FieldProps) {
  return (
    <>
      <Text label="Slippage %" value={state.slippage} onChange={(slippage) => update({ slippage })} />
      <Choose
        label="Slippage on"
        value={state.scope}
        options={[
          ['every_fill', 'entries and exits'],
          ['entry_only', 'entries only'],
          ['exit_only', 'exits only'],
        ]}
        onChange={(scope) => update({ scope })}
      />
    </>
  )
}

function VixOrigin({ state, update }: FieldProps) {
  const catalogue = useUnderlyings()
  const chains = (catalogue.data?.underlyings ?? []).filter(
    (each) => each.kind === 'index' && each.instruments.some((one) => one.instrument === 'options'),
  )
  const others = chains.map((each) => each.name).filter((name) => name !== CANONICAL_VIX_SOURCE)
  const listed = [...new Set([...others, ...(state.vixOrigin ? [state.vixOrigin] : [])])]
  return (
    <Choose
      label="VIX from"
      value={state.vixOrigin}
      options={[['', "NIFTY's chain"], ...listed.map((name) => [name, name] as const)]}
      onChange={(vixOrigin) => update({ vixOrigin })}
    />
  )
}

export function VixFields({ state, update }: FieldProps) {
  return (
    <>
      <Choose
        label="VIX rule"
        value={state.vixOp}
        options={[
          ['off', 'off'],
          ['above', 'above'],
          ['below', 'below'],
        ]}
        onChange={(vixOp) => update({ vixOp })}
      />
      {state.vixOp !== 'off' && (
        <>
          <Text label="India VIX" value={state.vixValue} onChange={(vixValue) => update({ vixValue })} />
          <Choose
            label="VIX at"
            value={state.vixAt}
            options={[
              ['entry', 'the entry'],
              ['day_open', "the day's open"],
            ]}
            onChange={(vixAt) => update({ vixAt })}
          />
          <VixOrigin state={state} update={update} />
        </>
      )}
    </>
  )
}

function DteFields({ state, update }: FieldProps) {
  return (
    <>
      <Chips label="Keep DTE" all={DTES} chosen={state.dte} onChange={(dte) => update({ dte })} />
      <button type="button" onClick={() => update({ dte: [...DTES], dteMore: '' })}>
        0–6
      </button>
      <button type="button" onClick={() => update({ dte: [0], dteMore: '' })}>
        Expiry day only
      </button>
      <Text label="Custom DTE" value={state.dteMore} onChange={(dteMore) => update({ dteMore })} />
    </>
  )
}

function RegimeFields({ run, state, update }: FieldProps & { run: string }) {
  const daily = useDaily(run, 'base', true)
  const choices = regimeChoices(daily.data?.days ?? [])
  if (daily.isPending) {
    return null
  }
  if (failedFirst(daily)) {
    return <ReadFailure what="The regime labels" query={daily} />
  }
  if (choices.length === 0) {
    return <p className={styles.note}>No regime labels in this run's days</p>
  }
  return (
    <>
      <ReadFailure what="The regime labels" query={daily} />
      {choices.map(([kind, labels]) => (
        <Chips
          key={kind}
          label={regimeName(kind)}
          all={labels}
          chosen={state.regimes[kind] ?? []}
          onChange={(chosen) => update({ regimes: { ...state.regimes, [kind]: chosen } })}
        />
      ))}
    </>
  )
}

export function DayFields({ run, state, update }: FieldProps & { run: string }) {
  return (
    <>
      <DteFields state={state} update={update} />
      <Chips
        label="Keep weekdays"
        all={WEEKDAYS}
        chosen={state.weekdays}
        onChange={(weekdays) => update({ weekdays })}
      />
      <Text label="Excluded dates" value={state.excluded} onChange={(excluded) => update({ excluded })} />
      <SpecialSessionsField value={state.special} onChange={(special) => update({ special })} />
      <RegimeFields run={run} state={state} update={update} />
    </>
  )
}

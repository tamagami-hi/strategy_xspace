import { useEffect, useState } from 'react'
import { useInstruments } from '../../api/queries/replay'
import type { Instrument } from '../../api/types/replay'
import { ReadFailure } from '../../components/ReadFailure'
import { instrumentName } from '../../format/instrument'
import { strikeText } from '../../format/strike'
import styles from '../../styles/replayCharts.module.css'
import { type ChartSource, isStrikeKind, legSource, nearestStrike, sourceKey, sourceName } from './source'

const SECURITY = 'security'

export interface LegChoice {
  leg: number
  instrument: Instrument
}

function legOptions(legs: readonly LegChoice[]) {
  return legs.flatMap(({ leg, instrument }) => {
    const source = legSource(instrument)
    return source === null ? [] : [{ key: `${leg} ${sourceKey(source)}`, leg, source }]
  })
}

function SecuritySearch({ date, chosen, onChosen }: { date: string; chosen: Instrument | null; onChosen: (security: Instrument) => void }) {
  const [search, setSearch] = useState('')
  const found = useInstruments(search, date)
  const others = (found.data?.items ?? []).filter((each) => each.security_id !== chosen?.security_id)
  const offered = chosen ? [chosen, ...others] : others
  return (
    <>
      <input
        type="search"
        aria-label="Find a security"
        placeholder="Find a security"
        value={search}
        onChange={(event) => setSearch(event.target.value)}
      />
      <select
        aria-label="Security"
        value={chosen === null ? '' : String(chosen.security_id)}
        onChange={(event) => {
          const security = offered.find((each) => String(each.security_id) === event.target.value)
          if (security) {
            onChosen(security)
          }
        }}
      >
        <option value="" disabled>
          {offered.length === 0 ? 'type two letters' : 'choose one'}
        </option>
        {offered.map((each) => (
          <option key={each.security_id} value={each.security_id}>
            {instrumentName(each)}
          </option>
        ))}
      </select>
      <ReadFailure what="The securities" query={found} />
    </>
  )
}

export function SourcePicker({
  source,
  underlying,
  date,
  strikes,
  spot,
  legs,
  onSource,
}: {
  source: ChartSource
  underlying: string
  date: string
  strikes: readonly number[]
  spot: number | null
  legs: readonly LegChoice[]
  onSource: (source: ChartSource) => void
}) {
  const [asking, setAsking] = useState(false)
  const nearest = nearestStrike(strikes, spot)
  const atm = spot === null ? null : nearest
  const offered = legOptions(legs)
  const key = sourceKey(source)
  const searching = asking || source.kind === SECURITY
  useEffect(() => setAsking(false), [key])
  const chosen = searching ? SECURITY : source.kind
  const pick = (value: string) => {
    const picked = offered.find((each) => each.key === value)
    setAsking(value === SECURITY)
    if (picked) {
      onSource(picked.source)
    } else if (isStrikeKind(value)) {
      const strike = 'strike' in source ? source.strike : nearest
      if (strike !== null) {
        onSource({ kind: value, strike })
      }
    } else if (value === 'spot' || value === 'vix' || value === 'atm_straddle') {
      onSource({ kind: value })
    }
  }
  return (
    <>
      <select aria-label="Chart of" value={chosen} onChange={(event) => pick(event.target.value)}>
        <optgroup label="Underlying">
          <option value="spot">{sourceName({ kind: 'spot' }, underlying)}</option>
          <option value="vix">India VIX</option>
        </optgroup>
        <optgroup label="Straddle">
          <option value="atm_straddle">ATM straddle</option>
          <option value="straddle">Straddle at a strike</option>
        </optgroup>
        <optgroup label="Option">
          <option value="ce">CE at a strike</option>
          <option value="pe">PE at a strike</option>
        </optgroup>
        {offered.length > 0 && (
          <optgroup label="The strategy's legs">
            {offered.map((each) => (
              <option key={each.key} value={each.key}>
                {`Leg ${each.leg + 1}: ${sourceName(each.source, underlying)}`}
              </option>
            ))}
          </optgroup>
        )}
        <optgroup label="Elsewhere">
          <option value={SECURITY}>Another security</option>
        </optgroup>
      </select>
      {'strike' in source && !searching && (
        <select
          aria-label="Strike"
          className={styles.strike}
          value={source.strike}
          onChange={(event) => onSource({ kind: source.kind, strike: Number(event.target.value) })}
        >
          {strikes.map((strike) => (
            <option key={strike} value={strike}>
              {strike === atm ? `${strikeText(strike)} ATM` : strikeText(strike)}
            </option>
          ))}
        </select>
      )}
      {searching && (
        <SecuritySearch
          date={date}
          chosen={source.kind === SECURITY ? source.security : null}
          onChosen={(security) => onSource({ kind: SECURITY, security })}
        />
      )}
    </>
  )
}

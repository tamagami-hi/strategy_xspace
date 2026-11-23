import styles from '../styles/builder.module.css'
import { MoreOptions } from './Disclosure'
import type { BreakoutDraft, Draft } from './draft'
import { CheckOn, Chips, Choose, Numeric } from './fields'
import { moreBreakout } from './plainEntry'

const KINDS = [
  ['intraday', 'the same day'],
  ['btst', 'the previous day'],
  ['positional', 'previous days'],
] as const

const SOURCES = [
  ['spot', 'the spot'],
  ['future', 'a future'],
  ['leg', 'a leg'],
] as const

const SLOTS = [
  ['current', 'current'],
  ['mid', 'mid'],
  ['far', 'far'],
] as const

const SIDES = [
  ['either', 'either side'],
  ['high', 'the high'],
  ['low', 'the low'],
] as const

const BUFFERS = [
  ['none', 'none'],
  ['points', '₹ points'],
  ['pct', '% of the end'],
] as const

const PATH = '/entry'

function Source({ breakout, change, ids }: { breakout: BreakoutDraft; change: (patch: Partial<BreakoutDraft>) => void; ids: string[] }) {
  return (
    <>
      <Choose label="Range of" value={breakout.source} options={SOURCES} onChange={(source) => change({ source })} path={`${PATH}/source`} />
      {breakout.source === 'future' && (
        <Choose label="Range future" value={breakout.sourceSlot} options={SLOTS} onChange={(sourceSlot) => change({ sourceSlot })} />
      )}
      {breakout.source === 'leg' && (
        <Choose
          label="Range leg"
          value={breakout.sourceLeg}
          options={[['', 'choose a leg'], ...ids.map((id) => [id, id] as const)]}
          onChange={(sourceLeg) => change({ sourceLeg })}
        />
      )}
    </>
  )
}

function breakoutSet(breakout: BreakoutDraft) {
  const opens = breakout.onHigh.length + breakout.onLow.length > 0
  return breakout.bufferKind !== 'none' || breakout.checkOn !== 'ltp' || opens || breakout.stopAtRange
}

export function BreakoutFields({ draft, update }: { draft: Draft; update: (patch: Partial<Draft>) => void }) {
  const { breakout } = draft
  const change = (patch: Partial<BreakoutDraft>) => update({ breakout: { ...breakout, ...patch } })
  const ids = [...draft.legs, ...draft.lazyLegs].map((each) => each.id)
  return (
    <>
      <div className={styles.row}>
        <Choose label="Range drawn on" value={breakout.kind} options={KINDS} onChange={(kind) => change({ kind })} path={`${PATH}/kind`} />
        {breakout.kind === 'positional' && (
          <Numeric label="Range days" value={breakout.rangeDays} onChange={(rangeDays) => change({ rangeDays })} path={`${PATH}/range_days`} />
        )}
        <Source breakout={breakout} change={change} ids={ids} />
        <Numeric label="Range starts" type="time" value={breakout.start} onChange={(start) => change({ start })} path={`${PATH}/range_start`} />
        <Numeric label="Range ends" type="time" value={breakout.end} onChange={(end) => change({ end })} path={`${PATH}/range_end`} />
      </div>
      <div className={styles.row}>
        <Choose label="Breakout counts on" value={breakout.side} options={SIDES} onChange={(side) => change({ side })} path={`${PATH}/breakout`} />
      </div>
      <MoreOptions holds="a buffer, what checks it, the legs each side opens" isSet={breakoutSet(breakout)} says={moreBreakout(breakout)}>
        <div className={styles.row}>
          <Choose label="Buffer" value={breakout.bufferKind} options={BUFFERS} onChange={(bufferKind) => change({ bufferKind })} />
          {breakout.bufferKind !== 'none' && (
            <Numeric label="Buffer value" value={breakout.buffer} onChange={(buffer) => change({ buffer })} path={`${PATH}/buffer`} />
          )}
          <CheckOn
            label="Breakout checked on"
            kind={breakout.checkOn}
            timeframe={breakout.checkTimeframe}
            onKind={(checkOn) => change({ checkOn })}
            onTimeframe={(checkTimeframe) => change({ checkTimeframe })}
          />
        </div>
        <Chips label="On high, opens" all={ids} chosen={breakout.onHigh} onChange={(onHigh) => change({ onHigh })} />
        <Chips label="On low, opens" all={ids} chosen={breakout.onLow} onChange={(onLow) => change({ onLow })} />
        <label>
          <input
            type="checkbox"
            checked={breakout.stopAtRange}
            onChange={(event) => change({ stopAtRange: event.target.checked })}
          />
          Stop at the opposite end of the range
        </label>
      </MoreOptions>
    </>
  )
}

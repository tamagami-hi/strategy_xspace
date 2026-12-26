import type { ReactNode } from 'react'
import { ArrowDownIcon, ArrowUpIcon, CloseIcon } from '../components/icons'
import { StyleButtons, Timeframe } from '../replay/charts/PaneTools'
import { SourcePicker } from '../replay/charts/SourcePicker'
import { paneWidth } from '../replay/charts/candleDay'
import type { Width } from '../replay/charts/layouts'
import type { ChartSource } from '../replay/charts/source'
import styles from '../styles/whatIfCharts.module.css'
import { ChartPlace } from './ChartPlace'
import { type Content, type Ladder, contentName, contentOf, distanceWords, sourceOf, whyNoSource } from './contents'
import type { ChartLook, ListedChart } from './remembered'
import type { Nearby } from './useNearby'

export interface ShownChart {
  source: ChartSource
  name: string
  look: ChartLook
}

export interface ChartDay {
  underlying: string
  date: string
  step: number
  noChain: string | null
  ladder: Ladder
}

export type Way = 'up' | 'down'

const NO_PATH_START = 'the index is unknown at the start'
const AT_AN_END: Record<Way, string> = { up: 'It is the first chart already', down: 'It is the last chart already' }

function MoveButton({ way, name, isLast, onMove }: { way: Way; name: string; isLast: boolean; onMove: () => void }) {
  return (
    <button
      type="button"
      data-variant="ghost"
      data-does={way}
      aria-label={`Move ${name} ${way}`}
      aria-disabled={isLast}
      title={isLast ? AT_AN_END[way] : `Move ${way}`}
      onClick={isLast ? undefined : onMove}
    >
      {way === 'up' ? <ArrowUpIcon /> : <ArrowDownIcon />}
    </button>
  )
}

function Missing({ why, onAtTheMoney }: { why: string; onAtTheMoney: (() => void) | null }) {
  return (
    <div className={styles.missing}>
      <p>{why}</p>
      {onAtTheMoney && (
        <button type="button" onClick={onAtTheMoney}>
          Show the strike at the money instead
        </button>
      )}
    </div>
  )
}

function Choices({
  source,
  look,
  day,
  onContent,
  onLook,
}: {
  source: ChartSource
  look: ChartLook
  day: ChartDay
  onContent: (content: Content) => void
  onLook: (look: ChartLook) => void
}) {
  const { underlying, date, step, noChain, ladder } = day
  const choose = (next: ChartSource) => {
    const content = contentOf(next, ladder)
    if (content !== null) {
      onContent(content)
    }
  }
  return (
    <>
      <SourcePicker
        pricedOnly
        source={source}
        underlying={underlying}
        date={date}
        strikes={ladder.strikes}
        spot={ladder.atm}
        legs={[]}
        chained={noChain === null && ladder.atm !== null}
        candles={step > 1}
        noChain={noChain ?? NO_PATH_START}
        futures={[]}
        onSource={choose}
      />
      <Timeframe compact width={paneWidth(look.width, step) as Width} off={false} step={step} onWidth={(width) => onLook({ ...look, width })} />
      <StyleButtons style={look.style} width={paneWidth(look.width, step)} onStyle={(style) => onLook({ ...look, style })} />
    </>
  )
}

export function ChartCard({
  chart,
  at,
  of,
  day,
  near,
  watch,
  onContent,
  onLook,
  onMove,
  onRemove,
  draw,
}: {
  chart: ListedChart
  at: number
  of: number
  day: ChartDay
  near: boolean
  watch: Nearby['watch']
  onContent: (content: Content) => void
  onLook: (look: ChartLook) => void
  onMove: (way: Way) => void
  onRemove: () => void
  draw: (shown: ShownChart) => ReactNode
}) {
  const { content, look } = chart
  const { ladder } = day
  const source = sourceOf(content, ladder)
  const why = whyNoSource(content, ladder)
  const name = contentName(content, day.underlying, ladder)
  const toTheMoney = 'steps' in content && ladder.atm !== null ? () => onContent({ ...content, steps: 0 }) : null
  return (
    <ChartPlace
      place={chart.id}
      label={`Chart ${at + 1} of ${of}: ${name}`}
      name={name}
      distance={'steps' in content && source !== null ? distanceWords(content.steps) : undefined}
      near={near}
      watch={watch}
      choices={source && <Choices source={source} look={look} day={day} onContent={onContent} onLook={onLook} />}
      actions={
        <>
          <MoveButton way="up" name={name} isLast={at === 0} onMove={() => onMove('up')} />
          <MoveButton way="down" name={name} isLast={at === of - 1} onMove={() => onMove('down')} />
          <button type="button" data-variant="ghost" data-does="remove" aria-label={`Remove ${name}`} title="Remove" onClick={onRemove}>
            <CloseIcon />
          </button>
        </>
      }
    >
      {source === null ? <Missing why={why ?? ''} onAtTheMoney={toTheMoney} /> : draw({ source, name, look })}
    </ChartPlace>
  )
}

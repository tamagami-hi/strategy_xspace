import { type ReactNode, useId } from 'react'
import { MoreIcon } from '../components/icons'
import { StyleButtons, Timeframe } from '../replay/charts/PaneTools'
import { SourcePicker } from '../replay/charts/SourcePicker'
import { paneWidth } from '../replay/charts/candleDay'
import type { Width } from '../replay/charts/layouts'
import type { ChartSource } from '../replay/charts/source'
import { useOpenMenu } from '../replay/charts/useOpenMenu'
import styles from '../styles/whatIfCharts.module.css'
import { type Content, type Ladder, contentOf, distanceWords } from './contents'
import { type ChartLook, type ListedChart, isSpot } from './remembered'

export interface ChartDay {
  underlying: string
  date: string
  step: number
  noChain: string | null
  ladder: Ladder
}

const NO_START = 'the index is unknown at the start'

export function ChartChoices({
  chart,
  source,
  name,
  day,
  onContent,
  onLook,
  children,
}: {
  chart: ListedChart
  source: ChartSource | null
  name: string
  day: ChartDay
  onContent: (content: Content) => void
  onLook: (look: ChartLook) => void
  children: ReactNode
}) {
  const { open, setOpen, held } = useOpenMenu()
  const id = useId()
  const { content, look } = chart
  const { underlying, date, step, noChain, ladder } = day
  const width = paneWidth(look.width, step)
  const choose = (next: ChartSource) => {
    const chosen = contentOf(next, ladder)
    if (chosen !== null) {
      onContent(chosen)
    }
  }
  return (
    <div ref={held} className={styles.choices}>
      <button
        type="button"
        data-variant="ghost"
        className={styles.more}
        aria-label={`Choices of ${name}`}
        title="Choices"
        aria-expanded={open}
        aria-controls={id}
        onClick={() => setOpen(!open)}
      >
        <MoreIcon />
      </button>
      <div id={id} className={styles.fold} data-open={open}>
        {'steps' in content && source !== null && <span className={styles.distance}>{distanceWords(content.steps)}</span>}
        {source !== null && !isSpot(chart) && (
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
            noChain={noChain ?? NO_START}
            futures={[]}
            onSource={choose}
          />
        )}
        <Timeframe compact width={width as Width} off={false} step={step} onWidth={(next) => onLook({ ...look, width: next })} />
        <StyleButtons style={look.style} width={width} onStyle={(style) => onLook({ ...look, style })} />
        {children}
      </div>
    </div>
  )
}

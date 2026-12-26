import type { ReactNode } from 'react'
import { ArrowDownIcon, ArrowUpIcon, CloseIcon, SwapIcon } from '../components/icons'
import { PaneGuard } from '../replay/charts/PaneGuard'
import type { ChartSource } from '../replay/charts/source'
import paneStyles from '../styles/replayCharts.module.css'
import styles from '../styles/whatIfCharts.module.css'
import { ChartChoices, type ChartDay } from './ChartChoices'
import { type Content, contentName, sourceOf, whyNoSource } from './contents'
import { type ChartLook, type ListedChart, isSpot } from './remembered'
import type { Does } from './useGoal'
import type { Nearby } from './useNearby'

export interface ShownChart {
  id: string
  source: ChartSource
  name: string
  look: ChartLook
}

export interface CardActions {
  onContent: (content: Content) => void
  onLook: (look: ChartLook) => void
  onRemove: () => void
  onUp?: () => void
  onDown?: () => void
  onSwap?: () => void
}

interface CardProps extends CardActions {
  chart: ListedChart
  at: number
  of: number
  big: boolean
  day: ChartDay
  near: boolean
  watch?: Nearby['watch']
  swapsWith?: string
  onPointed?: () => void
  draw: (shown: ShownChart) => ReactNode
}

const FIRST_ALREADY = 'It is the first small chart already'
const LAST_ALREADY = 'It is the last chart already'
const SPOT_STAYS = 'The spot is always on the page'

function Action({ does, name, title, stuck, onPress, children }: { does: Does; name: string; title: string; stuck?: string; onPress?: () => void; children: ReactNode }) {
  return (
    <button
      type="button"
      data-variant="ghost"
      data-does={does}
      aria-label={name}
      aria-disabled={onPress === undefined}
      title={onPress === undefined ? stuck : title}
      onClick={onPress}
    >
      {children}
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

export function ChartCard({ chart, at, of, big, day, near, watch, swapsWith, onPointed, draw, ...on }: CardProps) {
  const { content, look, id } = chart
  const { ladder } = day
  const source = sourceOf(content, ladder)
  const name = contentName(content, day.underlying, ladder)
  const toTheMoney = 'steps' in content && ladder.atm !== null ? () => on.onContent({ ...content, steps: 0 }) : null
  return (
    <section
      ref={watch}
      tabIndex={-1}
      data-place={id}
      data-near={near}
      data-big={big}
      aria-label={`Chart ${at + 1} of ${of}: ${name}`}
      className={`${paneStyles.pane} ${styles.card}`}
      onPointerEnter={onPointed}
      onFocus={onPointed}
    >
      <div className={`${paneStyles.bar} ${styles.bar}`}>
        <h3 className={styles.name} title={name}>
          {name}
        </h3>
        {swapsWith !== undefined && (
          <Action does="swap" name={`Swap ${name} with ${swapsWith}`} title={`Swap with ${swapsWith}`} onPress={on.onSwap}>
            <SwapIcon />
          </Action>
        )}
        <ChartChoices chart={chart} source={source} name={name} day={day} onContent={on.onContent} onLook={on.onLook}>
          <div className={styles.actions}>
            {!big && (
              <>
                <Action does="up" name={`Move ${name} up`} title="Move up" stuck={FIRST_ALREADY} onPress={on.onUp}>
                  <ArrowUpIcon />
                </Action>
                <Action does="down" name={`Move ${name} down`} title="Move down" stuck={LAST_ALREADY} onPress={on.onDown}>
                  <ArrowDownIcon />
                </Action>
              </>
            )}
            <Action does="remove" name={`Remove ${name}`} title="Remove" stuck={SPOT_STAYS} onPress={isSpot(chart) ? undefined : on.onRemove}>
              <CloseIcon />
            </Action>
          </div>
        </ChartChoices>
      </div>
      <div className={paneStyles.frame}>
        {near && (
          <PaneGuard name={name} reset={JSON.stringify([source, look])}>
            {source === null ? <Missing why={whyNoSource(content, ladder) ?? ''} onAtTheMoney={toTheMoney} /> : draw({ id, source, name, look })}
          </PaneGuard>
        )}
      </div>
    </section>
  )
}

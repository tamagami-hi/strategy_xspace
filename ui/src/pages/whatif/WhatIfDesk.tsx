import { type CSSProperties, type ReactNode, type RefObject, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { useWhatIfPicture } from '../../api/queries/whatif'
import type { WhatIfOffer } from '../../api/types/whatif'
import type { EventKind } from '../../api/types/whatifEvents'
import { rootFontPixels } from '../../charts/figures'
import { FailedRead } from '../../components/FailedRead'
import { Tabs } from '../../components/Tabs'
import { Notice, useDismissal, useFading } from '../../replay/Afloat'
import { FullScreen, RefusedNotice, useFullScreenRefusal } from '../../replay/FullScreen'
import { LayoutPicker } from '../../replay/Strip'
import { sourceKey } from '../../replay/charts/source'
import { replayStore } from '../../replay/replayStore'
import { LOST_GRACE_MS } from '../../replay/stream'
import { useKeys } from '../../replay/useKeys'
import { useLasting } from '../../replay/useLasting'
import { useReplayMoves } from '../../replay/useReplayMoves'
import type { ReplaySession } from '../../replay/useReplaySession'
import { useReplayStream } from '../../replay/useReplayStream'
import { useWorkTop } from '../../replay/useWorkTop'
import afloat from '../../styles/replayAfloat.module.css'
import styles from '../../styles/whatIf.module.css'
import chartStyles from '../../styles/whatIfCharts.module.css'
import type { ShownChart } from '../../whatif/ChartCard'
import { BigCharts, ChartList } from '../../whatif/ChartList'
import { Divider, SHARE_VARIABLE } from '../../whatif/Divider'
import { PlacedChart } from '../../whatif/PlacedChart'
import type { BegunWhatIf } from '../../whatif/begun'
import { Announcements } from '../../whatif/events/Announcements'
import { BandLine, ShortWarnings } from '../../whatif/events/ShortWarnings'
import { blockGoal } from '../../whatif/events/blockGoal'
import { askedCharts, contentOfKey, namedCharts } from '../../whatif/contents'
import { usePivotLines } from '../../whatif/pivots'
import { BIG_LAYOUTS, rememberSwitches, rememberedSwitches } from '../../whatif/remembered'
import { STACKED_BELOW_REM } from '../../whatif/share'
import { standingPicture, versionToAsk } from '../../whatif/standing'
import { useCharts } from '../../whatif/useCharts'
import { useGoal } from '../../whatif/useGoal'
import { useNearby } from '../../whatif/useNearby'
import { olderRuleWords } from '../../whatif/words'
import { Problems } from '../admin/Problems'
import { useKept } from '../shell/kept'
import { ClockRow } from './ClockRow'
import { KeepPicture } from './KeepPicture'
import { StatusLine } from './StatusLine'
import { PARTS } from './parts'
import { useKeeping } from './useKeeping'
import { useLiveSeries } from './useLiveSeries'
import type { WhatIf } from './useWhatIf'

const MINUTE = 60
const CHARTS = 'charts'
const BASIS = 'basis'
const TABS: readonly (readonly [string, string, string?])[] = [[CHARTS, 'Charts'], ...PARTS.map(({ id, title, words }) => [id, title, words] as const)]
const NO_STRIKES: readonly number[] = []
const LOST = 'The stream dropped. The browser tries again by itself; if nothing moves, press Start again.'
const LIVE_LOST = 'The stream dropped. The browser tries again by itself; if nothing moves, load the page anew: the picture is kept.'

function useStacked(box: RefObject<HTMLElement | null>) {
  const [stacked, setStacked] = useState(false)
  useLayoutEffect(() => {
    const held = box.current
    if (held === null) {
      return undefined
    }
    const measure = () => {
      const width = held.getBoundingClientRect().width / rootFontPixels()
      setStacked(width > 0 && width < STACKED_BELOW_REM)
    }
    measure()
    const watching = typeof ResizeObserver === 'function' ? new ResizeObserver(measure) : null
    watching?.observe(held)
    return () => watching?.disconnect()
  }, [box])
  return stacked
}

function useSwitches() {
  const [switches, setSwitches] = useState(rememberedSwitches)
  useEffect(() => rememberSwitches(switches), [switches])
  return [switches, setSwitches] as const
}

function useFocusKept(play: RefObject<HTMLButtonElement | null>) {
  useEffect(() => {
    if (document.activeElement === document.body) {
      play.current?.focus({ preventScroll: true })
    }
  }, [play])
}

export function WhatIfDesk({
  session,
  begun,
  offer,
  whatIf,
  question,
  page,
}: {
  session: ReplaySession
  begun: BegunWhatIf
  offer: WhatIfOffer
  whatIf: WhatIf
  question: ReactNode
  page: RefObject<HTMLElement | null>
}) {
  const { id, grid, underlying, date, chain, noChain = null, noSpot = null } = session
  const isLive = session.live !== undefined
  const isEnded = session.live?.snapshot === true
  const { setting } = begun
  const root = useRef<HTMLDivElement>(null)
  const split = useRef<HTMLDivElement>(null)
  const play = useRef<HTMLButtonElement>(null)
  const after = isLive ? root : play
  useWorkTop(root, split)
  useFocusKept(play)
  const stacked = useStacked(root)
  const { view, moves: stream } = useReplayStream(id)
  const moves = useReplayMoves(id, grid, stream)
  useKeys(moves, MINUTE, !isLive)
  const dropped = useLasting(view.lost, LOST_GRACE_MS)
  const hideNote = () => replayStore.say(null)
  useFading(whatIf.note, hideNote)
  const refusal = useFullScreenRefusal()
  const older = useDismissal(begun.olderRule !== null)
  const list = useCharts()
  const goal = useGoal(root, list.charts)
  const { near, watch } = useNearby(stacked ? 'window' : 'column')
  const [pointed, setPointed] = useState<string | null>(null)
  const [tab, setTab] = useKept<string>('whatif:tab', CHARTS)
  const [switches, setSwitches] = useSwitches()
  const { state } = view
  const position = state?.ts ?? setting.start_ts
  const live = state?.what_if ?? null
  useLiveSeries(session, live)
  const ladder = { strikes: chain?.strikes ?? NO_STRIKES, atm: setting.strikes.at_the_money_paise }
  const day = { underlying, date, step: grid.step_seconds ?? 1, noChain, ladder }
  const big = list.charts.slice(0, list.big).map((each) => each.id)
  const asked = askedCharts(list.charts, new Set([...big, ...near]), ladder)
  const { picture: newest, query, retry } = useWhatIfPicture(id, versionToAsk(live), asked)
  const picture = standingPicture(newest, live)
  const { refused: notKept, forget, ...keeping } = useKeeping(id, retry)
  const everyKey = askedCharts(list.charts, new Set(list.charts.map((each) => each.id)), ladder)
  const shown = useMemo(() => everyKey, [everyKey.join(',')])
  const pivots = usePivotLines(picture, { isShown: switches.pivots, isJudged: offer.marks.paths === true })
  const open = (next: string) => {
    blockGoal.ask(null)
    setTab(next)
  }
  const explain = (kind: EventKind) => {
    setTab(BASIS)
    blockGoal.ask(kind)
  }
  const draw = ({ id: place, ...chart }: ShownChart) => (
    <PlacedChart key={`${place} ${sourceKey(chart.source)}`} chart={{ ...chart, session, position }} {...{ picture, setting, switches, pivots }} />
  )
  const addChart = (contract: string) => {
    const content = contentOfKey(contract, ladder)
    if (content !== null) {
      list.addOnce(content)
    }
  }
  const part = PARTS.find((each) => each.id === tab)
  return (
    <div ref={root} tabIndex={isLive ? -1 : undefined} className={styles.desk}>
      <div className={styles.row}>
        {question}
        {!isLive && <ClockRow grid={grid} state={state} moves={moves} playRef={play} />}
        <LayoutPicker layout={list.layout} offered={BIG_LAYOUTS} onLayout={list.lay} />
        <FullScreen of={page} onRefused={refusal.onRefused} isSmall />
      </div>
      <StatusLine
        {...{ state, noSpot, live, picture }}
        ts={position}
        marks={offer.marks}
        warnings={
          <>
            <BandLine {...{ offer, setting }} onExplain={() => open(BASIS)} />
            <ShortWarnings picture={picture} onExplain={explain} />
          </>
        }
      >
        {!isEnded && <KeepPicture picture={picture} {...keeping} />}
      </StatusLine>
      <Announcements picture={picture} position={position} after={after} onExplain={explain} />
      <div ref={split} className={chartStyles.split} data-stacked={stacked} style={{ [SHARE_VARIABLE]: `${list.share}%` } as CSSProperties}>
        <BigCharts list={list} day={day} onGoal={goal} onPointed={setPointed} draw={draw} />
        {!stacked && <Divider share={list.share} box={split} onShare={list.divide} />}
        <Tabs label="The column" className={chartStyles.column} tabs={TABS} chosen={part?.id ?? CHARTS} onChoose={open}>
          {part === undefined ? (
            <ChartList {...{ list, day, near, watch, draw }} target={pointed} onGoal={goal} />
          ) : (
            <>
              {part.words !== undefined && <h2 className={styles.words}>{part.words}</h2>}
              <part.Body
                {...{ session, offer, setting, live, picture, position, shown, switches }}
                charts={namedCharts(list.charts, underlying, ladder)}
                asking={whatIf.asking}
                refused={whatIf.refused}
                onAsk={(wish) => void whatIf.ask(wish)}
                onSwitches={setSwitches}
                onChart={addChart}
              />
            </>
          )}
        </Tabs>
        <div className={afloat.afloat}>
          {older.open && begun.olderRule !== null && (
            <Notice name="the note on the rule" text={olderRuleWords(begun.olderRule, setting.rule_version)} after={after} onDismiss={older.dismiss} />
          )}
          <RefusedNotice refusal={refusal} after={after} />
          {whatIf.note !== null && <Notice text={whatIf.note} name="the note" after={after} onDismiss={hideNote} />}
          {notKept !== null && <Notice text={notKept} name="why it was not kept" after={after} onDismiss={forget} />}
          {query.isError && (
            <div className={styles.failed}>
              <FailedRead what="The picture" error={query.error} />
              <button type="button" onClick={retry}>
                Try again
              </button>
            </div>
          )}
          {view.error && (
            <p role="alert" className={styles.problem}>
              {view.error.message}
            </p>
          )}
          {dropped && (
            <p role="alert" className={styles.problem}>
              {isLive ? LIVE_LOST : LOST}
            </p>
          )}
          <Problems error={moves.problem ?? whatIf.problem} />
        </div>
      </div>
    </div>
  )
}

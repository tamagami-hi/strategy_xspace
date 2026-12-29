import styles from '../../styles/replayCharts.module.css'
import { mergedTitle, widthOff } from './candleDay'
import { type Style, WIDTHS, type Width } from './layouts'

const STYLES: readonly (readonly [Style, string, string])[] = [
  ['candles', 'Candles', 'M7 4v3M7 17v3M5 7h4v10H5zM17 3v5M17 15v6M15 8h4v7h-4z'],
  ['line', 'Line', 'm3 17 5-6 4 4 9-10'],
]
const TO_LATEST = 'M5 5l7 7-7 7M13 5l7 7-7 7'
const TO_FIT = 'M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5'
const FIT_TITLE = 'Fit: frame the whole day, its bars drawn in as they come, and fit their prices; a drag, a zoom or Latest turns it off'
const RULER = 'M3 17 17 3l4 4L7 21zM7 13l2 2M10 10l2 2M13 7l2 2'
const MEASURE_TITLE = 'Measure: drag from one point to another, or hold Shift and drag; Escape clears it'
const ONE_SECOND_ONLY = "a condition's chart draws its lines at the second the engine read them"

function Glyph({ path }: { path: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.75} className={styles.glyph} aria-hidden="true" focusable="false">
      <path d={path} />
    </svg>
  )
}

interface TimeframeProps {
  compact: boolean
  width: Width
  off: boolean
  step: number
  onWidth: (width: Width) => void
}

export function Timeframe({ compact, width, off, step, onWidth }: TimeframeProps) {
  const title = off ? ONE_SECOND_ONLY : undefined
  const reasonOf = (each: number) => widthOff(each, step)
  if (compact) {
    return (
      <select aria-label="Timeframe" title={title ?? mergedTitle(width, step)} disabled={off} className={styles.timeframe} value={width} onChange={(event) => onWidth(Number(event.target.value) as Width)}>
        {WIDTHS.map(([each, text]) => (
          <option key={each} value={each} disabled={reasonOf(each) !== null} title={reasonOf(each) ?? mergedTitle(each, step)}>
            {text}
          </option>
        ))}
      </select>
    )
  }
  return (
    <div role="group" aria-label="Timeframe" title={title} className={styles.group}>
      {WIDTHS.map(([each, text]) => (
        <button
          key={each}
          type="button"
          aria-pressed={each === width}
          disabled={off || reasonOf(each) !== null}
          title={reasonOf(each) ?? mergedTitle(each, step)}
          onClick={() => onWidth(each)}
        >
          {text}
        </button>
      ))}
    </div>
  )
}

interface PaneButtonsProps {
  style: Style
  width: number
  fit: boolean
  measuring: boolean
  onStyle: (style: Style) => void
  onLatest: () => void
  onFit: (fit: boolean) => void
  onMeasuring: (measuring: boolean) => void
}

export function StyleButtons({ style, width, onStyle }: Pick<PaneButtonsProps, 'style' | 'width' | 'onStyle'>) {
  return (
    <div role="group" aria-label="Drawn as" className={styles.group}>
      {STYLES.map(([each, text, path]) => (
        <button key={each} type="button" aria-label={text} title={text} aria-pressed={each === style} disabled={width === 1} onClick={() => onStyle(each)}>
          <Glyph path={path} />
        </button>
      ))}
    </div>
  )
}

export function FitButton({ fit, title, className, onPress }: { fit: boolean; title: string; className?: string; onPress: () => void }) {
  return (
    <button type="button" aria-label="Fit" title={title} aria-pressed={fit} className={className} onClick={onPress}>
      <Glyph path={TO_FIT} />
    </button>
  )
}

export function PaneButtons({ style, width, fit, measuring, onStyle, onLatest, onFit, onMeasuring }: PaneButtonsProps) {
  return (
    <>
      <StyleButtons style={style} width={width} onStyle={onStyle} />
      <div className={styles.group}>
        <button type="button" aria-label="Latest" title="Go to the latest bar" onClick={onLatest}>
          <Glyph path={TO_LATEST} />
        </button>
        <FitButton fit={fit} title={FIT_TITLE} onPress={() => onFit(!fit)} />
        <button type="button" aria-label="Measure" title={MEASURE_TITLE} aria-pressed={measuring} onClick={() => onMeasuring(!measuring)}>
          <Glyph path={RULER} />
        </button>
      </div>
    </>
  )
}

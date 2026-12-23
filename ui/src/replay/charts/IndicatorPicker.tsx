import { useState } from 'react'
import { type ChartTheme, useChartTheme } from '../../charts/chartTheme'
import styles from '../../styles/replayCharts.module.css'
import { CURVE_LADDER_NOTE, INDICATORS, type IndicatorKey, LADDER_FACTOR, LADDER_NOTE, SLOTS, isLadderFactor } from './indicatorLines'
import { LineChoices, linesTicked } from './LineChoices'
import type { LineChoice } from './strategyLines'
import { useOpenMenu } from './useOpenMenu'

const NO_LINES: readonly LineChoice[] = []
const NONE_ON: readonly string[] = []
const EVERY_INDICATOR: readonly IndicatorKey[] = INDICATORS.map(([key]) => key)

interface PickerProps {
  chosen: readonly IndicatorKey[]
  unavailable: Partial<Record<IndicatorKey, string>>
  onChosen: (chosen: IndicatorKey[]) => void
  offered?: readonly IndicatorKey[]
  atEnd?: boolean
  lines?: readonly LineChoice[]
  linesOn?: readonly string[]
  minutes?: string | null
  onLines?: (on: string[]) => void
  ladderFactor?: number
  onLadderFactor?: (factor: number) => void
}

function factorText(factor: number) {
  return Number.isInteger(factor * 100) ? factor.toFixed(2) : String(factor)
}

function LadderFactor({ factor, onFactor }: { factor: number; onFactor: (factor: number) => void }) {
  const [draft, setDraft] = useState(() => factorText(factor))
  const typed = (text: string) => {
    setDraft(text)
    const asked = Number(text)
    if (text.trim() !== '' && isLadderFactor(asked) && asked !== factor) {
      onFactor(asked)
    }
  }
  return (
    <label className={styles.ladderFactor} title={LADDER_NOTE}>
      Ladder line ×
      <input type="number" step="any" value={draft} onChange={(event) => typed(event.target.value)} onBlur={() => setDraft(factorText(factor))} />
    </label>
  )
}

function swatchOf(key: IndicatorKey, theme: ChartTheme) {
  return theme.series[SLOTS[key] % theme.series.length]
}

function toggled(chosen: readonly IndicatorKey[], key: IndicatorKey, on: boolean) {
  return on ? [...chosen.filter((each) => each !== key), key] : chosen.filter((each) => each !== key)
}

export function IndicatorPicker({
  chosen,
  unavailable,
  onChosen,
  offered = EVERY_INDICATOR,
  atEnd = false,
  lines = NO_LINES,
  linesOn = NONE_ON,
  onLines = () => {},
  minutes = null,
  ladderFactor = LADDER_FACTOR,
  onLadderFactor,
}: PickerProps) {
  const { open, setOpen, held } = useOpenMenu()
  const theme = useChartTheme()
  const ladderNote = onLadderFactor ? LADDER_NOTE : CURVE_LADDER_NOTE
  const shown = chosen.filter((key) => unavailable[key] === undefined).length + linesTicked(lines, linesOn)

  return (
    <div ref={held} className={styles.indicators} data-end={atEnd || undefined}>
      <button type="button" aria-expanded={open} aria-pressed={shown > 0} onClick={() => setOpen(!open)}>
        {shown > 0 ? `Indicators ${shown}` : 'Indicators'}
      </button>
      {open && (
        <div role="group" aria-label="Indicators shown" className={styles.indicatorMenu}>
          {INDICATORS.filter(([key]) => offered.includes(key)).map(([key, label]) => {
            const reason = unavailable[key]
            return (
              <label key={key} title={reason ?? (key === 'ladder' ? ladderNote : undefined)}>
                <input
                  type="checkbox"
                  checked={chosen.includes(key) && reason === undefined}
                  disabled={reason !== undefined}
                  onChange={(event) => onChosen(toggled(chosen, key, event.target.checked))}
                />
                <span className={styles.swatch} style={{ background: swatchOf(key, theme) }} aria-hidden="true" />
                {label}
              </label>
            )
          })}
          {unavailable.vwap && <p className={styles.indicatorNote}>{unavailable.vwap}</p>}
          {onLadderFactor && <LadderFactor factor={ladderFactor} onFactor={onLadderFactor} />}
          <LineChoices choices={lines} on={linesOn} onChange={onLines} minutes={minutes} />
        </div>
      )}
    </div>
  )
}

import { type ChartTheme, useChartTheme } from '../../charts/chartTheme'
import styles from '../../styles/replayCharts.module.css'
import { INDICATORS, type IndicatorKey, LADDER_NOTE, LADDER_TITLE, SLOTS, ladderShade } from './indicatorLines'
import { LineChoices, linesTicked } from './LineChoices'
import type { LineChoice } from './strategyLines'
import { useOpenMenu } from './useOpenMenu'

const NO_LINES: readonly LineChoice[] = []
const NONE_ON: readonly string[] = []

interface PickerProps {
  chosen: readonly IndicatorKey[]
  unavailable: Partial<Record<IndicatorKey, string>>
  onChosen: (chosen: IndicatorKey[]) => void
  lines?: readonly LineChoice[]
  linesOn?: readonly string[]
  onLines?: (on: string[]) => void
}

function swatchOf(key: IndicatorKey, theme: ChartTheme) {
  const ladder = key === 'ladder' ? ladderShade(LADDER_TITLE, theme.sequential) : null
  return ladder ?? theme.series[SLOTS[key] % theme.series.length]
}

function toggled(chosen: readonly IndicatorKey[], key: IndicatorKey, on: boolean) {
  return on ? [...chosen.filter((each) => each !== key), key] : chosen.filter((each) => each !== key)
}

export function IndicatorPicker({ chosen, unavailable, onChosen, lines = NO_LINES, linesOn = NONE_ON, onLines = () => {} }: PickerProps) {
  const { open, setOpen, held } = useOpenMenu()
  const theme = useChartTheme()
  const shown = chosen.filter((key) => unavailable[key] === undefined).length + linesTicked(lines, linesOn)

  return (
    <div ref={held} className={styles.indicators}>
      <button type="button" aria-expanded={open} aria-pressed={shown > 0} onClick={() => setOpen(!open)}>
        {shown > 0 ? `Indicators ${shown}` : 'Indicators'}
      </button>
      {open && (
        <div role="group" aria-label="Indicators shown" className={styles.indicatorMenu}>
          {INDICATORS.map(([key, label]) => {
            const reason = unavailable[key]
            return (
              <label key={key} title={reason ?? (key === 'ladder' ? LADDER_NOTE : undefined)}>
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
          <p className={styles.indicatorNote}>{LADDER_NOTE}</p>
          <LineChoices choices={lines} on={linesOn} onChange={onLines} />
        </div>
      )}
    </div>
  )
}

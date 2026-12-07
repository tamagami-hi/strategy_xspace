import { useChartTheme } from '../../charts/chartTheme'
import styles from '../../styles/replayCharts.module.css'
import { INDICATORS, type IndicatorKey, SLOTS } from './indicatorLines'
import { LineChoices, linesTicked } from './LineChoices'
import type { LineChoice } from './strategyLines'
import { useOpenMenu } from './useOpenMenu'

const NO_LINES: readonly LineChoice[] = []
const NONE_ON: readonly string[] = []
const NONE_HIDDEN: readonly IndicatorKey[] = []

interface PickerProps {
  chosen: readonly IndicatorKey[]
  unavailable: Partial<Record<IndicatorKey, string>>
  hidden?: readonly IndicatorKey[]
  onChosen: (chosen: IndicatorKey[]) => void
  lines?: readonly LineChoice[]
  linesOn?: readonly string[]
  onLines?: (on: string[]) => void
}

function toggled(chosen: readonly IndicatorKey[], key: IndicatorKey, on: boolean) {
  return on ? [...chosen.filter((each) => each !== key), key] : chosen.filter((each) => each !== key)
}

export function IndicatorPicker({ chosen, unavailable, hidden = NONE_HIDDEN, onChosen, lines = NO_LINES, linesOn = NONE_ON, onLines = () => {} }: PickerProps) {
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
          {INDICATORS.filter(([key]) => !hidden.includes(key)).map(([key, label]) => {
            const reason = unavailable[key]
            return (
              <label key={key} title={reason}>
                <input
                  type="checkbox"
                  checked={chosen.includes(key) && reason === undefined}
                  disabled={reason !== undefined}
                  onChange={(event) => onChosen(toggled(chosen, key, event.target.checked))}
                />
                <span className={styles.swatch} style={{ background: theme.series[SLOTS[key] % theme.series.length] }} aria-hidden="true" />
                {label}
              </label>
            )
          })}
          {unavailable.vwap && <p className={styles.indicatorNote}>{unavailable.vwap}</p>}
          <LineChoices choices={lines} on={linesOn} onChange={onLines} />
        </div>
      )}
    </div>
  )
}

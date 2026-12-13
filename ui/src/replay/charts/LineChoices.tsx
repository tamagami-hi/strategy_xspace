import { useChartTheme } from '../../charts/chartTheme'
import styles from '../../styles/replayCharts.module.css'
import { lineColour } from './conditionLayer'
import { type LineChoice, isTicked } from './strategyLines'

interface LineChoicesProps {
  choices: readonly LineChoice[]
  on: readonly string[]
  onChange: (on: string[]) => void
  minutes?: string | null
}

function toggled(on: readonly string[], choice: LineChoice, ticked: boolean) {
  const others = on.filter((each) => each !== choice.id && !choice.formerIds.includes(each))
  return ticked ? [...others, choice.id] : others
}

export function linesTicked(choices: readonly LineChoice[], on: readonly string[]) {
  return choices.filter((choice) => isTicked(choice, on)).length
}

export function LineChoices({ choices, on, onChange, minutes = null }: LineChoicesProps) {
  const theme = useChartTheme()
  if (choices.length === 0) {
    return null
  }
  return (
    <div role="group" aria-label="Strategy lines" className={styles.lineChoices}>
      <p className={styles.indicatorNote}>Strategy lines</p>
      {minutes && <p className={styles.indicatorNote}>{minutes}</p>}
      {choices.map((choice) => (
        <label key={choice.id} title={choice.title}>
          <input type="checkbox" checked={isTicked(choice, on)} onChange={(event) => onChange(toggled(on, choice, event.target.checked))} />
          <span
            className={styles.swatch}
            style={{ background: choice.slot === null ? theme.muted : lineColour(theme, choice.slot) }}
            aria-hidden="true"
          />
          <span className={styles.lineChoice}>{choice.label}</span>
        </label>
      ))}
    </div>
  )
}

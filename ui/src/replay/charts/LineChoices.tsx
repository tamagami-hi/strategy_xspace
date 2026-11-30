import { useChartTheme } from '../../charts/chartTheme'
import styles from '../../styles/replayCharts.module.css'
import { lineColour } from './conditionLayer'
import type { LineChoice } from './strategyLines'

interface LineChoicesProps {
  choices: readonly LineChoice[]
  on: readonly string[]
  onChange: (on: string[]) => void
}

function toggled(on: readonly string[], id: string, ticked: boolean) {
  const others = on.filter((each) => each !== id)
  return ticked ? [...others, id] : others
}

export function linesTicked(choices: readonly LineChoice[], on: readonly string[]) {
  return choices.filter((choice) => on.includes(choice.id)).length
}

export function LineChoices({ choices, on, onChange }: LineChoicesProps) {
  const theme = useChartTheme()
  if (choices.length === 0) {
    return null
  }
  return (
    <div role="group" aria-label="Strategy lines" className={styles.lineChoices}>
      <p className={styles.indicatorNote}>Strategy lines</p>
      {choices.map((choice) => (
        <label key={choice.id} title={choice.title}>
          <input type="checkbox" checked={on.includes(choice.id)} onChange={(event) => onChange(toggled(on, choice.id, event.target.checked))} />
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

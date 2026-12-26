import styles from '../../styles/whatIfLines.module.css'
import type { Switches } from '../switches'

const NAMES: readonly (readonly [keyof Switches, string])[] = [
  ['cloud', 'The cloud'],
  ['outline', "The day's first cloud, as an outline"],
  ['trace', 'The edges as drawn 60 minutes before'],
  ['closest', 'The ten closest paths'],
  ['pivots', 'The levels of the day before'],
  ['realDay', 'The whole real day'],
]

export type SwitchNotes = Partial<Record<keyof Switches, string | null>>

export function ChartSwitches({
  switches,
  notes,
  onSwitches,
}: {
  switches: Switches
  notes: SwitchNotes
  onSwitches: (switches: Switches) => void
}) {
  return (
    <fieldset className={styles.switches}>
      <legend>Shown in the charts</legend>
      {NAMES.map(([key, name]) => (
        <div key={key}>
          <label>
            <input type="checkbox" checked={switches[key]} onChange={(event) => onSwitches({ ...switches, [key]: event.target.checked })} />
            {name}
          </label>
          {(notes[key] ?? null) !== null && <p className={styles.note}>{notes[key]}</p>}
        </div>
      ))}
    </fieldset>
  )
}

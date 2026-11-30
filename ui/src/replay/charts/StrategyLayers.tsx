import { useId } from 'react'
import styles from '../../styles/replayCharts.module.css'
import { ALL_LAYERS, type Layers } from './layouts'
import { useOpenMenu } from './useOpenMenu'

const NAMES: readonly (readonly [keyof Layers, string, string])[] = [
  ['boxes', 'Boxes', "each position's box: its entry, stop and target zones and its R:R"],
  ['levels', 'Levels', 're-entry, momentum, range, daily limit and other levels the strategy waits on'],
  ['lines', 'Lines', 'the lines an entry or exit condition compares, and the marks of what fired'],
]

export function StrategyLayers({ layers = ALL_LAYERS, onLayers }: { layers?: Layers; onLayers: (layers: Layers) => void }) {
  const { open, setOpen, held } = useOpenMenu()
  const menu = useId()
  return (
    <div ref={held} className={styles.indicators}>
      <button type="button" aria-expanded={open} aria-controls={open ? menu : undefined} onClick={() => setOpen(!open)}>
        Strategy
      </button>
      {open && (
        <div id={menu} role="group" aria-label="The strategy drawn" className={styles.indicatorMenu}>
          {NAMES.map(([key, label, title]) => (
            <label key={key} title={title}>
              <input type="checkbox" checked={layers[key]} onChange={(event) => onLayers({ ...layers, [key]: event.target.checked })} />
              {label}
            </label>
          ))}
        </div>
      )}
    </div>
  )
}

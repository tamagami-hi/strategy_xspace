import { useEffect, useRef, useState } from 'react'
import { useChartTheme } from '../../charts/chartTheme'
import styles from '../../styles/replayCharts.module.css'
import { INDICATORS, type IndicatorKey, SLOTS } from './indicatorLines'

interface PickerProps {
  chosen: readonly IndicatorKey[]
  unavailable: Partial<Record<IndicatorKey, string>>
  notes: Partial<Record<IndicatorKey, string>>
  onChosen: (chosen: IndicatorKey[]) => void
}

function toggled(chosen: readonly IndicatorKey[], key: IndicatorKey, on: boolean) {
  return on ? [...chosen.filter((each) => each !== key), key] : chosen.filter((each) => each !== key)
}

export function IndicatorPicker({ chosen, unavailable, notes, onChosen }: PickerProps) {
  const [open, setOpen] = useState(false)
  const held = useRef<HTMLDivElement>(null)
  const theme = useChartTheme()
  const shown = chosen.filter((key) => unavailable[key] === undefined).length

  useEffect(() => {
    if (!open) {
      return undefined
    }
    const away = (event: PointerEvent) => {
      if (!held.current?.contains(event.target as Node)) {
        setOpen(false)
      }
    }
    const key = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        setOpen(false)
      }
    }
    document.addEventListener('pointerdown', away)
    window.addEventListener('keydown', key)
    return () => {
      document.removeEventListener('pointerdown', away)
      window.removeEventListener('keydown', key)
    }
  }, [open])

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
              <label key={key} title={reason ?? notes[key]}>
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
          {(unavailable.vwap ?? notes.vwap) && <p className={styles.indicatorNote}>{unavailable.vwap ?? notes.vwap}</p>}
        </div>
      )}
    </div>
  )
}

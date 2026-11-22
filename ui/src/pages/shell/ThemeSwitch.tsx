import { useState } from 'react'
import styles from '../../styles/shell.module.css'

const STORED = 'ssp-theme'
const THEMES = ['system', 'light', 'dark'] as const
const NAMES = { system: 'System theme', light: 'Light', dark: 'Dark' } as const
type Theme = (typeof THEMES)[number]

function stored(): Theme {
  try {
    const found = localStorage.getItem(STORED)
    return found === 'light' || found === 'dark' ? found : 'system'
  } catch {
    return 'system'
  }
}

function keep(theme: Theme) {
  try {
    if (theme === 'system') {
      localStorage.removeItem(STORED)
    } else {
      localStorage.setItem(STORED, theme)
    }
  } catch {
    return
  }
}

export function applyTheme(theme: Theme) {
  if (theme === 'system') {
    delete document.documentElement.dataset.theme
  } else {
    document.documentElement.dataset.theme = theme
  }
}

export function applyStoredTheme() {
  applyTheme(stored())
}

export function ThemeSwitch() {
  const [theme, setTheme] = useState<Theme>(stored)
  function choose(next: Theme) {
    setTheme(next)
    keep(next)
    applyTheme(next)
  }
  return (
    <select
      aria-label="Theme"
      className={styles.theme}
      value={theme}
      onChange={(event) => choose(event.target.value as Theme)}
    >
      {THEMES.map((each) => (
        <option key={each} value={each}>
          {NAMES[each]}
        </option>
      ))}
    </select>
  )
}

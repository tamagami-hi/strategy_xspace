import type { ReactNode } from 'react'
import { ErrorIcon, WarningIcon } from '../../components/icons'
import layout from '../../styles/setup.module.css'

export function SetupSection({ title, id, children }: { title: string; id: string; children: ReactNode }) {
  return (
    <fieldset id={id} tabIndex={-1} className={layout.panel}>
      <legend className={layout.panelHead}>
        <h2>{title}</h2>
      </legend>
      {children}
    </fieldset>
  )
}

export function SetupWarning({ children }: { children: ReactNode }) {
  return (
    <p role="note" className={layout.warning}>
      <WarningIcon />
      <span>{children}</span>
    </p>
  )
}

export function SetupProblems({ alert = false, children }: { alert?: boolean; children: ReactNode }) {
  return (
    <div role={alert ? 'alert' : undefined} className={layout.problems}>
      <ErrorIcon />
      {children}
    </div>
  )
}

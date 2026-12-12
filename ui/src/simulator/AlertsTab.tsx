import { type FormEvent, useState } from 'react'
import { useAddAlert, useEditAlert, useRemoveAlert } from '../api/queries/book'
import type { AlertAsked, AlertKind, BookAlert } from '../api/types/book'
import { Problems } from '../pages/admin/Problems'
import styles from '../styles/simulator.module.css'
import { ALERT_KINDS, alertStatus, alertText, askedOf, levelLabel, levelText } from './alertWords'

interface AlertFormProps {
  label: string
  submit: string
  kind: AlertKind
  level: string
  pending: boolean
  onKind: (kind: AlertKind) => void
  onLevel: (level: string) => void
  onAsk: (asked: AlertAsked) => void
  onCancel?: () => void
}

function AlertForm({ label, submit, kind, level, pending, onKind, onLevel, onAsk, onCancel }: AlertFormProps) {
  const asked = askedOf(kind, level)
  const sent = (event: FormEvent) => {
    event.preventDefault()
    if (asked !== null) {
      onAsk(asked)
    }
  }
  return (
    <form aria-label={label} className={styles.alertForm} onSubmit={sent}>
      <label>
        Alert on
        <select value={kind} onChange={(event) => onKind(event.target.value as AlertKind)}>
          {ALERT_KINDS.map(([value, words]) => (
            <option key={value} value={value}>
              {words}
            </option>
          ))}
        </select>
      </label>
      <label>
        {levelLabel(kind)}
        <input type="text" inputMode="decimal" value={level} onChange={(event) => onLevel(event.target.value)} />
      </label>
      <button type="submit" disabled={asked === null || pending}>
        {submit}
      </button>
      {onCancel !== undefined && (
        <button type="button" onClick={onCancel}>
          Cancel
        </button>
      )}
    </form>
  )
}

interface AlertsTabProps {
  id: string
  underlying: string
  alerts: readonly BookAlert[]
}

export function AlertsTab({ id, underlying, alerts }: AlertsTabProps) {
  const [adding, setAdding] = useState({ kind: 'target' as AlertKind, level: '' })
  const [editing, setEditing] = useState<{ id: number; kind: AlertKind; level: string } | null>(null)
  const [problem, setProblem] = useState<Error | null>(null)
  const add = useAddAlert()
  const edit = useEditAlert()
  const remove = useRemoveAlert()
  const added = (alert: AlertAsked) => {
    setProblem(null)
    add.mutateAsync({ id, alert }).then(() => setAdding({ ...adding, level: '' }), setProblem)
  }
  const saved = (alert: number, asked: AlertAsked) => {
    setProblem(null)
    edit.mutateAsync({ id, alert, asked }).then(() => setEditing(null), setProblem)
  }
  const removed = (alert: number) => {
    setProblem(null)
    remove.mutateAsync({ id, alert }).catch(setProblem)
  }
  return (
    <div className={styles.tab}>
      <AlertForm
        label="Add an alert"
        submit="Add"
        kind={adding.kind}
        level={adding.level}
        pending={add.isPending}
        onKind={(kind) => setAdding({ kind, level: '' })}
        onLevel={(level) => setAdding({ ...adding, level })}
        onAsk={added}
      />
      <Problems error={problem} />
      {alerts.length === 0 ? (
        <p className={styles.note}>No alerts set</p>
      ) : (
        <ul aria-label="Alerts" className={styles.alerts}>
          {alerts.map((alert) => (
            <li key={alert.id} data-fired={alert.fired_ts !== null}>
              <span>{alertText(alert, underlying)}</span>
              <span className={styles.muted}>{alertStatus(alert)}</span>
              {editing?.id === alert.id ? (
                <AlertForm
                  label={`Edit alert ${alert.id}`}
                  submit="Save"
                  kind={editing.kind}
                  level={editing.level}
                  pending={edit.isPending}
                  onKind={(kind) => setEditing({ ...editing, kind, level: '' })}
                  onLevel={(level) => setEditing({ ...editing, level })}
                  onAsk={(asked) => saved(alert.id, asked)}
                  onCancel={() => setEditing(null)}
                />
              ) : (
                alert.fired_ts === null && (
                  <span className={styles.file}>
                    <button type="button" aria-label={`Edit alert ${alert.id}`} onClick={() => setEditing({ id: alert.id, kind: alert.kind, level: levelText(alert) })}>
                      Edit
                    </button>
                    <button type="button" aria-label={`Remove alert ${alert.id}`} disabled={remove.isPending} onClick={() => removed(alert.id)}>
                      Remove
                    </button>
                  </span>
                )
              )}
            </li>
          ))}
        </ul>
      )}
    </div>
  )
}

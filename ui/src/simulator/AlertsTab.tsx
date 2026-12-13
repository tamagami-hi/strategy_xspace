import { type FormEvent, useState } from 'react'
import { useAddAlert, useEditAlert, useRemoveAlert } from '../api/queries/book'
import type { AlertAsked, AlertCrosses, AlertKind, BookAlert } from '../api/types/book'
import { Problems } from '../pages/admin/Problems'
import styles from '../styles/simulator.module.css'
import { ALERT_KINDS, CROSSINGS, alertStatus, alertText, askedOf, crosses, crossesOf, levelLabel, levelText } from './alertWords'

interface AlertFormProps {
  label: string
  submit: string
  kind: AlertKind
  level: string
  way: AlertCrosses | null
  pending: boolean
  onKind: (kind: AlertKind) => void
  onLevel: (level: string) => void
  onWay: (way: AlertCrosses | null) => void
  onAsk: (asked: AlertAsked) => void
  onCancel?: () => void
}

function AlertForm({ label, submit, kind, level, way, pending, onKind, onLevel, onWay, onAsk, onCancel }: AlertFormProps) {
  const asked = askedOf(kind, level, way)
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
      {crosses(kind) && (
        <label>
          Direction
          <select value={way ?? ''} onChange={(event) => onWay(crossesOf(event.target.value))}>
            <option value="">Choose one</option>
            {CROSSINGS.map(([value, words]) => (
              <option key={value} value={value}>
                {words}
              </option>
            ))}
          </select>
        </label>
      )}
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

interface Asking {
  kind: AlertKind
  level: string
  way: AlertCrosses | null
}

interface AlertsTabProps {
  id: string
  underlying: string
  alerts: readonly BookAlert[]
}

export function AlertsTab({ id, underlying, alerts }: AlertsTabProps) {
  const [adding, setAdding] = useState<Asking>({ kind: 'target', level: '', way: null })
  const [editing, setEditing] = useState<(Asking & { id: number }) | null>(null)
  const [problem, setProblem] = useState<Error | null>(null)
  const add = useAddAlert()
  const edit = useEditAlert()
  const remove = useRemoveAlert()
  const added = (alert: AlertAsked) => {
    setProblem(null)
    add.mutateAsync({ id, alert }).then(() => setAdding({ ...adding, level: '', way: null }), setProblem)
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
        way={adding.way}
        pending={add.isPending}
        onKind={(kind) => setAdding({ kind, level: '', way: null })}
        onLevel={(level) => setAdding({ ...adding, level })}
        onWay={(way) => setAdding({ ...adding, way })}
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
                  way={editing.way}
                  pending={edit.isPending}
                  onKind={(kind) => setEditing({ ...editing, kind, level: '', way: null })}
                  onLevel={(level) => setEditing({ ...editing, level })}
                  onWay={(way) => setEditing({ ...editing, way })}
                  onAsk={(asked) => saved(alert.id, asked)}
                  onCancel={() => setEditing(null)}
                />
              ) : (
                alert.fired_ts === null && (
                  <span className={styles.file}>
                    <button type="button" aria-label={`Edit alert ${alert.id}`} onClick={() => setEditing({ id: alert.id, kind: alert.kind, level: levelText(alert), way: alert.crosses ?? null })}>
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

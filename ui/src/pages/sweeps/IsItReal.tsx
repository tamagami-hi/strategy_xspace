import { ACTIVE } from '../../api/queries/runs'
import type { Sweep } from '../../api/types/sweeps'
import type { AdjustedPValue, Validation, ValidationScope } from '../../api/types/validation'
import { type Column, VirtualTable } from '../../components/VirtualTable'
import resultStyles from '../../styles/results.module.css'
import styles from '../../styles/runs.module.css'
import { FAMILY, type Unit, basisText, bestText, figureRows, flatText, reasonText, scopeText, trialsText } from './isItRealText'

const HEADERS = ['Figure', 'Value', 'Against', 'Detail', 'Trials']
const P_PLACES = 4

const P_COLUMNS: Column<AdjustedPValue>[] = [
  { key: 'trial', header: 'Trial', cell: (row) => row.trial_index },
  { key: 't', header: 't', cell: (row) => row.t.toFixed(2) },
  { key: 'p', header: 'p', cell: (row) => row.p_value.toFixed(P_PLACES) },
  { key: 'holm', header: 'Holm', cell: (row) => row.holm.toFixed(P_PLACES) },
  { key: 'bh', header: 'Benjamini-Hochberg', cell: (row) => row.benjamini_hochberg.toFixed(P_PLACES) },
  { key: 'by', header: 'Benjamini-Yekutieli', cell: (row) => row.benjamini_yekutieli.toFixed(P_PLACES) },
]

function absentText(sweep: Sweep) {
  if (ACTIVE.includes(sweep.status)) {
    return 'These figures come when the sweep is done.'
  }
  return sweep.status === 'done'
    ? 'This sweep finished before these figures were kept, so it has none.'
    : 'This sweep did not finish, so it has none of these figures.'
}

function scopeName(scope: ValidationScope) {
  return scope.window === null ? 'This sweep' : `Window ${scope.window}`
}

function unitOf(sweep: Sweep, objective: string): Unit {
  return sweep.best_trial?.metrics?.[objective]?.unit ?? null
}

function AdjustedPValues({ scope }: { scope: ValidationScope }) {
  const figure = scope.adjusted_p_values
  const label = `Adjusted p-values, ${scopeName(scope)}`
  if (figure.value === null) {
    return <p className={styles.note}>{`Adjusted p-values: ${reasonText(figure.unknown)}. ${trialsText(figure, FAMILY)}`}</p>
  }
  return (
    <details>
      <summary>{`Adjusted p-values, ${trialsText(figure, FAMILY)}`}</summary>
      <VirtualTable label={label} columns={P_COLUMNS} rows={figure.value} rowKey={(row) => row.trial_index} />
    </details>
  )
}

function Scope({ scope, unit }: { scope: ValidationScope; unit: Unit }) {
  const name = scopeName(scope)
  const flat = flatText(scope.flat_trials)
  return (
    <div role="group" aria-label={name} className={styles.page}>
      <h4>{name}</h4>
      <p className={styles.note}>{scopeText(scope)}</p>
      <p className={styles.note}>{bestText(scope.best, unit)}</p>
      {flat && <p className={styles.note}>{flat}</p>}
      <div className={resultStyles.wide}>
        <table aria-label={`Figures, ${name}`} className={resultStyles.metrics}>
          <thead>
            <tr>
              {HEADERS.map((header) => (
                <th key={header}>{header}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {figureRows(scope, unit).map((row) => (
              <tr key={row.name}>
                <td>{row.name}</td>
                <td>{row.value}</td>
                <td>{row.against}</td>
                <td>{row.detail}</td>
                <td>{row.trials}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <AdjustedPValues scope={scope} />
    </div>
  )
}

function Figures({ validation, unit }: { validation: Validation; unit: Unit }) {
  return (
    <>
      <p className={styles.note}>{basisText(validation.sharpe_basis)}</p>
      {validation.scopes.map((scope) => (
        <Scope key={scope.window ?? 'sweep'} scope={scope} unit={unit} />
      ))}
    </>
  )
}

export function IsItReal({ sweep }: { sweep: Sweep }) {
  const { validation } = sweep
  return (
    <section aria-label="Is it real" className={styles.page}>
      <h3>Is it real</h3>
      {validation ? (
        <Figures validation={validation} unit={unitOf(sweep, validation.objective)} />
      ) : (
        <p className={styles.note}>{absentText(sweep)}</p>
      )}
    </section>
  )
}

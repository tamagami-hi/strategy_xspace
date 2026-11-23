import type { ReactNode } from 'react'
import { Choose, Text } from '../../builder/fields'
import { counted } from '../../format/counts'
import styles from '../../styles/runs.module.css'
import layout from '../../styles/setup.module.css'
import { SetupSection, SetupWarning } from '../runs/SetupSection'
import { OBJECTIVES, objectiveText } from './objectives'
import type { Plan, PlannedParameter } from './parameters'
import { type SweepForm, embargoNote } from './sweepForm'
import { SWEEP_TITLES, sweepId } from './sweepSections'

const OBJECTIVE_CHOICES = [['', 'choose one'], ...OBJECTIVES.map((each) => [each.key, objectiveText(each)] as const)] as const

interface FormProps {
  form: SweepForm
  onChange: (change: Partial<SweepForm>) => void
}

function valuesText({ fixed, value, shown, count }: PlannedParameter) {
  if (fixed) {
    return `fixed at ${value}`
  }
  return count > shown.length ? `${shown.join(', ')}, and more: ${counted(count, 'values')}` : shown.join(', ')
}

export function ParametersSection({ plan }: { plan: Plan }) {
  return (
    <SetupSection title={SWEEP_TITLES.parameters} id={sweepId('parameters')}>
      {plan.parameters.length === 0 && plan.adjustments.length === 0 && (
        <p className={styles.note}>This strategy declares no parameters, and a sweep varies only those</p>
      )}
      {plan.parameters.length > 0 && (
        <table aria-label="The parameters" className={layout.table}>
          <thead>
            <tr>
              <th>Parameter</th>
              <th>A plain run's value</th>
              <th>Values it takes</th>
            </tr>
          </thead>
          <tbody>
            {plan.parameters.map((parameter) => (
              <tr key={parameter.name}>
                <td>{parameter.name}</td>
                <td>{parameter.value}</td>
                <td>{valuesText(parameter)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {plan.adjustments.length > 0 && (
        <p className={styles.note}>Not swept, adjusted on a trial's result instead: {plan.adjustments.join(', ')}</p>
      )}
    </SetupSection>
  )
}

export function SearchSection({ form, onChange, trials, children }: FormProps & { trials: string; children?: ReactNode }) {
  return (
    <SetupSection title={SWEEP_TITLES.search} id={sweepId('search')}>
      <div role="radiogroup" aria-label="Search" className={layout.pills}>
        {(['grid', 'random'] as const).map((search) => (
          <label key={search}>
            <input type="radio" name="search" checked={form.search === search} onChange={() => onChange({ search })} />
            {search}
          </label>
        ))}
      </div>
      {form.search === 'random' && (
        <div className={layout.fields}>
          <Text label="Samples" value={form.samples} onChange={(samples) => onChange({ samples })} />
          <Text label="Seed, optional" value={form.seed} onChange={(seed) => onChange({ seed })} />
        </div>
      )}
      <output aria-label="Trial count" className={layout.count}>
        {trials}
      </output>
      <div className={layout.fields}>
        <Choose
          label="Objective"
          value={form.objective}
          options={OBJECTIVE_CHOICES}
          onChange={(objective) => onChange({ objective })}
        />
      </div>
      <p className={styles.note}>A ratio that needs capital is blank for every trial of a sweep without one</p>
      {children}
    </SetupSection>
  )
}

export function WalkForwardSection({ form, onChange, embargo }: FormProps & { embargo: number | null }) {
  return (
    <SetupSection title={SWEEP_TITLES['walk-forward']} id={sweepId('walk-forward')}>
      <label className={styles.check}>
        <input
          type="checkbox"
          checked={form.walkForward}
          onChange={(event) => onChange({ walkForward: event.target.checked })}
        />
        Walk-forward
      </label>
      {form.walkForward && (
        <>
          <div className={layout.fields}>
            <Text label="In-sample days" value={form.inSample} onChange={(inSample) => onChange({ inSample })} />
            <Text label="Out-of-sample days" value={form.outOfSample} onChange={(outOfSample) => onChange({ outOfSample })} />
            <Text label="Step days" value={form.stepDays} onChange={(stepDays) => onChange({ stepDays })} />
          </div>
          <div role="radiogroup" aria-label="Windows" className={layout.pills}>
            {(['anchored', 'rolling'] as const).map((windows) => (
              <label key={windows}>
                <input type="radio" name="windows" checked={form.windows === windows} onChange={() => onChange({ windows })} />
                {windows}
              </label>
            ))}
          </div>
          <div className={layout.fields}>
            <Text label="Groups for PBO and CPCV, optional" value={form.cpcvGroups} onChange={(cpcvGroups) => onChange({ cpcvGroups })} />
          </div>
          <p className={styles.note}>{embargoNote(embargo)}</p>
        </>
      )}
    </SetupSection>
  )
}

export function LifetimeWarning({ trials }: { trials: number | null | undefined }) {
  const text =
    trials === null || trials === undefined
      ? "This strategy's lifetime trial count is not known yet; the deflated Sharpe ratio will count every trial"
      : `This strategy has ${counted(trials, 'trials')} in its lifetime; the deflated Sharpe ratio will count every one, and these too`
  return <SetupWarning>{text}</SetupWarning>
}

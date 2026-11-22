import type { ReactNode } from 'react'
import { Choose, Section, Text } from '../../builder/fields'
import { counted } from '../../format/counts'
import styles from '../../styles/runs.module.css'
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
    <Section title={SWEEP_TITLES.parameters} prefix="/parameters" issues={[]} id={sweepId('parameters')}>
      {plan.parameters.length === 0 && plan.adjustments.length === 0 && (
        <p className={styles.note}>This strategy declares no parameters, and a sweep varies only those</p>
      )}
      {plan.parameters.length > 0 && (
        <table aria-label="The parameters" className={styles.plainTable}>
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
    </Section>
  )
}

export function SearchSection({ form, onChange, trials, children }: FormProps & { trials: string; children?: ReactNode }) {
  return (
    <Section title={SWEEP_TITLES.search} prefix="/search" issues={[]} id={sweepId('search')}>
      <div role="radiogroup" aria-label="Search" className={styles.choices}>
        {(['grid', 'random'] as const).map((search) => (
          <label key={search}>
            <input type="radio" name="search" checked={form.search === search} onChange={() => onChange({ search })} />
            {search}
          </label>
        ))}
      </div>
      {form.search === 'random' && (
        <div className={styles.row}>
          <Text label="Samples" value={form.samples} onChange={(samples) => onChange({ samples })} />
          <Text label="Seed, optional" value={form.seed} onChange={(seed) => onChange({ seed })} />
        </div>
      )}
      <output aria-label="Trial count">{trials}</output>
      <Choose
        label="Objective"
        value={form.objective}
        options={OBJECTIVE_CHOICES}
        onChange={(objective) => onChange({ objective })}
      />
      <p className={styles.note}>A ratio that needs capital is blank for every trial of a sweep without one</p>
      {children}
    </Section>
  )
}

export function WalkForwardSection({ form, onChange, embargo }: FormProps & { embargo: number | null }) {
  return (
    <Section title={SWEEP_TITLES['walk-forward']} prefix="/split" issues={[]} id={sweepId('walk-forward')}>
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
          <div className={styles.row}>
            <Text label="In-sample days" value={form.inSample} onChange={(inSample) => onChange({ inSample })} />
            <Text label="Out-of-sample days" value={form.outOfSample} onChange={(outOfSample) => onChange({ outOfSample })} />
            <Text label="Step days" value={form.stepDays} onChange={(stepDays) => onChange({ stepDays })} />
          </div>
          <div role="radiogroup" aria-label="Windows" className={styles.choices}>
            {(['anchored', 'rolling'] as const).map((windows) => (
              <label key={windows}>
                <input type="radio" name="windows" checked={form.windows === windows} onChange={() => onChange({ windows })} />
                {windows}
              </label>
            ))}
          </div>
          <Text label="Groups for PBO and CPCV, optional" value={form.cpcvGroups} onChange={(cpcvGroups) => onChange({ cpcvGroups })} />
          <p className={styles.note}>{embargoNote(embargo)}</p>
        </>
      )}
    </Section>
  )
}

export function LifetimeWarning({ trials }: { trials: number | null | undefined }) {
  const text =
    trials === null || trials === undefined
      ? "This strategy's lifetime trial count is not known yet; the deflated Sharpe ratio will count every trial"
      : `This strategy has ${counted(trials, 'trials')} in its lifetime; the deflated Sharpe ratio will count every one, and these too`
  return (
    <p role="note" className={styles.warning}>
      {text}
    </p>
  )
}

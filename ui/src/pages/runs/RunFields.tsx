import type { Range } from '../../api/queries/strategies'
import type { PlanRow } from '../../api/types'
import { Choose, Text } from '../../builder/fields'
import styles from '../../styles/runs.module.css'
import layout from '../../styles/setup.module.css'
import { PlanCover } from './PlanCover'
import { planChoices } from './planCover'
import { type RunForm, capitalOf } from './setup'
import { SetupSection } from './SetupSection'
import { SETUP_TITLES, setupId } from './setupSections'

interface Covering {
  kinds: string[]
  range: Range | null
}

interface Props {
  form: RunForm
  onChange: (change: Partial<RunForm>) => void
  plans: PlanRow[]
  namePlaceholder: string
  covering?: Covering
}

export function RunFields({ form, onChange, plans, namePlaceholder, covering = { kinds: [], range: null } }: Props) {
  const capital = capitalOf(form.capital)
  const choices = planChoices(plans)
  return (
    <SetupSection title={SETUP_TITLES.run} id={setupId('run')}>
      <label>
        Run name
        <input
          className={layout.words}
          value={form.name}
          placeholder={namePlaceholder}
          onChange={(event) => onChange({ name: event.target.value })}
        />
      </label>
      <div className={layout.fields}>
        <div className={layout.field}>
          <Text label="Capital, ₹" value={form.capital} onChange={(text) => onChange({ capital: text })} />
          {form.capital.trim() === '' && <p className={styles.note}>No capital: P&L-only metrics</p>}
          {capital.problem && <p className={styles.problem}>{capital.problem}</p>}
        </div>
      </div>
      <div className={layout.plan}>
        <Choose label="Brokerage plan" value={form.plan} options={choices} onChange={(plan) => onChange({ plan })} />
        <PlanCover plans={plans} chosen={form.plan} kinds={covering.kinds} range={covering.range} />
      </div>
    </SetupSection>
  )
}

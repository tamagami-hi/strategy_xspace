import styles from '../styles/builder.module.css'
import { toDocument } from './draft'
import { ExpressionField } from './ExpressionField'
import type { FormProps } from './TimingSection'

export function ExitConditions({ draft, update }: Pick<FormProps, 'draft' | 'update'>) {
  const spec = toDocument(draft)
  const change = (index: number, expr: string) =>
    update({ exits: draft.exits.map((each, at) => (at === index ? { ...each, expr } : each)) })
  return (
    <>
      {draft.exits.map((each, index) => (
        <div key={index} className={styles.row}>
          <ExpressionField
            label={`Exit condition ${index + 1}`}
            value={each.expr}
            onChange={(expr) => change(index, expr)}
            spec={spec}
            path={`/exit_conditions/${index}/expr`}
          />
          <button type="button" onClick={() => update({ exits: draft.exits.filter((_, at) => at !== index) })}>
            Remove exit condition {index + 1}
          </button>
        </div>
      ))}
      <div className={styles.row}>
        <button type="button" onClick={() => update({ exits: [...draft.exits, { expr: '', exit: 'all' }] })}>
          Add an exit condition
        </button>
      </div>
    </>
  )
}

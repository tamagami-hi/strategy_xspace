import stacks from '../styles/stacks.module.css'
import type { ExitDraft } from './draft'
import { ExpressionField } from './ExpressionField'

interface ExitConditionsProps {
  exits: readonly ExitDraft[]
  onChange: (exits: ExitDraft[]) => void
  spec: unknown
  path: string
  owner?: string
}

function lowered(text: string) {
  return `${text.charAt(0).toLowerCase()}${text.slice(1)}`
}

export function ExitConditions({ exits, onChange, spec, path, owner }: ExitConditionsProps) {
  const name = owner === undefined ? 'Exit condition' : `${owner} exit condition`
  const change = (index: number, expr: string) => onChange(exits.map((each, at) => (at === index ? { ...each, expr } : each)))
  return (
    <>
      {exits.map((each, index) => (
        <div key={index} className={stacks.stack}>
          <ExpressionField
            label={`${name} ${index + 1}`}
            value={each.expr}
            onChange={(expr) => change(index, expr)}
            spec={spec}
            path={`${path}/${index}/expr`}
          />
          <button type="button" onClick={() => onChange(exits.filter((_, at) => at !== index))}>
            Remove {lowered(name)} {index + 1}
          </button>
        </div>
      ))}
      <div className={stacks.stack}>
        <button type="button" onClick={() => onChange([...exits, { expr: '', exit: 'all' }])}>
          {owner === undefined ? 'Add an exit condition' : `Add an exit condition to ${lowered(owner)}`}
        </button>
      </div>
    </>
  )
}

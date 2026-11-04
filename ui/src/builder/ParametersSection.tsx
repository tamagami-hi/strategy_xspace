import styles from '../styles/builder.module.css'
import { type ParameterDraft, parameter } from './draft'
import { Choose, Section, Text } from './fields'
import type { FormProps } from './TimingSection'

const SWEEPS = [
  ['none', 'none'],
  ['values', 'a list of values'],
  ['range', 'from, to and step'],
] as const

function Row({
  draft,
  number,
  change,
  remove,
}: {
  draft: ParameterDraft
  number: number
  change: (patch: Partial<ParameterDraft>) => void
  remove: () => void
}) {
  const path = `/parameters/${draft.name}`
  return (
    <div role="group" aria-label={`Parameter ${number}`} className={styles.row}>
      <Text label="Parameter name" value={draft.name} onChange={(name) => change({ name })} path={path} />
      <Text label="Value" value={draft.value} onChange={(value) => change({ value })} path={`${path}/value`} />
      <Choose label="Sweep" value={draft.sweep} options={SWEEPS} onChange={(sweep) => change({ sweep })} path={`${path}/sweep`} />
      {draft.sweep === 'values' && <Text label="Sweep values" value={draft.values} onChange={(values) => change({ values })} />}
      {draft.sweep === 'range' && (
        <>
          <Text label="From" value={draft.from} onChange={(from) => change({ from })} />
          <Text label="To" value={draft.to} onChange={(to) => change({ to })} />
          <Text label="Step" value={draft.step} onChange={(step) => change({ step })} />
        </>
      )}
      <button type="button" onClick={remove}>
        Remove parameter {number}
      </button>
    </div>
  )
}

function repeated(list: ParameterDraft[]) {
  const names = list.map((each) => each.name).filter((name) => name !== '')
  return [...new Set(names.filter((name, index) => names.indexOf(name) !== index))]
}

export function ParametersSection({ draft, update, issues }: FormProps) {
  const change = (index: number) => (patch: Partial<ParameterDraft>) =>
    update({ parameters: draft.parameters.map((each, at) => (at === index ? { ...each, ...patch } : each)) })
  return (
    <Section title="Parameters" prefix="/parameters" issues={issues}>
      <p className={styles.note}>
        Sweeps vary these and nothing else. A value is in the unit of the fields it sets: a percent, a time as HH:MM:SS, or paise
        where the document holds paise.
      </p>
      {draft.parameters.map((each, index) => (
        <Row
          key={index}
          draft={each}
          number={index + 1}
          change={change(index)}
          remove={() => update({ parameters: draft.parameters.filter((_, at) => at !== index) })}
        />
      ))}
      {repeated(draft.parameters).map((name) => (
        <p key={name} className={styles.problem}>
          Two parameters are named {name}: the document keeps only the last.
        </p>
      ))}
      <div className={styles.row}>
        <button type="button" onClick={() => update({ parameters: [...draft.parameters, parameter()] })}>
          Add a parameter
        </button>
      </div>
    </Section>
  )
}

import { type FormEvent, useRef, useState } from 'react'
import { meKey, useItems, useSend } from '../../api/queries/admin'
import type { CostRow } from '../../api/types/admin'
import { Chips } from '../../builder/fields'
import { type Column, VirtualTable } from '../../components/VirtualTable'
import { counted } from '../../format/counts'
import { istDate } from '../../format/time'
import styles from '../../styles/admin.module.css'
import { useConfirm } from './Confirm'
import { Fields, Panel, Submit } from './Panel'
import { Problems } from './Problems'
import { useKept } from '../shell/kept'

export type Draft = Record<string, string>

const WHOLE = '[0-9]+'
const LIST_MARK = ','

export interface Field {
  name: string
  label: string
  kind?: 'date' | 'time' | 'whole'
  choices?: readonly string[]
  many?: readonly string[]
  required?: boolean
}

export interface CostSpec<Row extends CostRow, Input> {
  title: string
  enterLabel: string
  formLabel: string
  path: string
  queryKey: string[]
  fields: Field[]
  help?: string
  columns: Column<Row>[]
  draft: (row: Row) => Draft
  input: (draft: Draft) => Input
  name: (row: Row) => string
  told: (input: Input) => string
}

export function listOf(text: string) {
  return text === '' ? [] : text.split(LIST_MARK)
}

export function listText(names: readonly string[] | null) {
  return (names ?? []).join(LIST_MARK)
}

function blank(fields: Field[]) {
  return Object.fromEntries(fields.map((field) => [field.name, field.choices?.[0] ?? '']))
}

function verifiedText(row: CostRow) {
  return row.verified_ts === null ? 'verified' : `verified ${istDate(row.verified_ts)}`
}

function Entry({ field, value, onChange }: { field: Field; value: string; onChange: (value: string) => void }) {
  if (field.many) {
    return <Chips label={field.label} all={field.many} chosen={listOf(value)} onChange={(chosen) => onChange(listText(chosen))} />
  }
  if (field.choices) {
    return (
      <label>
        {field.label}
        <select value={value} onChange={(event) => onChange(event.target.value)}>
          {field.choices.map((choice) => (
            <option key={choice}>{choice}</option>
          ))}
        </select>
      </label>
    )
  }
  const whole = field.kind === 'whole'
  return (
    <label>
      {field.label}
      <input
        type={whole || field.kind === undefined ? 'text' : field.kind}
        step={field.kind === 'time' ? 1 : undefined}
        inputMode={whole ? 'numeric' : undefined}
        pattern={whole ? WHOLE : undefined}
        required={field.required}
        value={value}
        onChange={(event) => onChange(event.target.value)}
      />
    </label>
  )
}

export function CostTable<Row extends CostRow, Input>({ spec }: { spec: CostSpec<Row, Input> }) {
  const rows = useItems<Row>(spec.queryKey, spec.path)
  const { ask, question } = useConfirm()
  const refresh = [spec.queryKey, meKey]
  const enter = useSend<Input, Row>('POST', () => spec.path, (input) => input, refresh)
  const change = useSend<{ row: Row; input: Input }, Row>(
    'PATCH',
    ({ row }) => `${spec.path}/${row.id}`,
    ({ input }) => input,
    refresh,
  )
  const verify = useSend<Row, Row>('POST', (row) => `${spec.path}/${row.id}/verify`, () => ({}), refresh)
  const [changing, setChanging] = useState<Row | null>(null)
  const [draft, setDraft] = useState<Draft>(() => blank(spec.fields))
  const [finding, setFinding] = useKept(`admin:costs:${spec.path}:finding`, '')
  const form = useRef<HTMLFormElement>(null)

  function finish() {
    setChanging(null)
    setDraft(blank(spec.fields))
  }
  function open(row: Row) {
    setChanging(row)
    setDraft(spec.draft(row))
    form.current?.querySelector<HTMLElement>('input, select')?.focus()
  }
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const input = spec.input(draft)
    if (changing === null) {
      ask(`Enter ${spec.told(input)}.`, () => enter.mutate(input, { onSuccess: finish }))
      return
    }
    const row = changing
    const was = row.verified ? ' It stops being verified.' : ''
    ask(`Change ${spec.name(row)} to ${spec.told(input)}.${was} Its source becomes your name.`, () =>
      change.mutate({ row, input }, { onSuccess: finish }),
    )
  }

  const all = rows.data?.items ?? []
  const wanted = finding.trim().toLowerCase()
  const shown = all.filter((row) => spec.name(row).toLowerCase().includes(wanted))
  const unverified = all.filter((row) => !row.verified).length
  const columns: Column<Row>[] = [
    ...spec.columns,
    {
      key: 'verified',
      header: 'Verified',
      rem: 11,
      cell: (row) =>
        row.verified ? (
          verifiedText(row)
        ) : (
          <button
            type="button"
            aria-label={`Verify ${spec.name(row)}`}
            onClick={() => ask(`Verify ${spec.name(row)}.`, () => verify.mutate(row))}
          >
            Verify
          </button>
        ),
    },
    {
      key: 'change',
      header: '',
      rem: 6,
      cell: (row) => (
        <button type="button" aria-label={`Change ${spec.name(row)}`} onClick={() => open(row)}>
          Change
        </button>
      ),
    },
    { key: 'source', header: 'Source', rem: 20, text: 'wrap', cell: (row) => row.source },
    { key: 'note', header: 'Note', rem: 24, text: 'wrap', cell: (row) => row.note },
  ]
  const formName = changing ? `Change ${spec.name(changing)}` : spec.formLabel
  const count = rows.isSuccess ? (
    <>
      {counted(all.length, 'rows')}, {unverified} unverified
    </>
  ) : undefined
  return (
    <div className={styles.page}>
      <form ref={form} className={styles.form} onSubmit={submit} aria-label={formName}>
        <h2>{formName}</h2>
        {spec.help && <p className={styles.formHelp}>{spec.help}</p>}
        <Fields>
          {spec.fields.map((field) => (
            <Entry
              key={field.name}
              field={field}
              value={draft[field.name]}
              onChange={(value) => setDraft({ ...draft, [field.name]: value })}
            />
          ))}
        </Fields>
        <Submit>
          {changing && (
            <button type="button" onClick={finish}>
              Stop changing it
            </button>
          )}
          <button type="submit" data-variant="primary">
            {changing ? 'Change the row' : spec.enterLabel}
          </button>
        </Submit>
      </form>
      <Problems error={rows.error ?? enter.error ?? change.error ?? verify.error} />
      <Panel title={spec.title} count={count}>
        <div className={styles.tools}>
          <label>
            Find a row
            <input value={finding} onChange={(event) => setFinding(event.target.value)} />
          </label>
        </div>
        <VirtualTable
          label={spec.title}
          columns={columns}
          rows={shown}
          rowKey={(row) => row.id}
          empty="No row is entered"
        />
      </Panel>
      {question}
    </div>
  )
}

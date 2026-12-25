import { useLocation } from '@tanstack/react-router'
import { useState } from 'react'
import { lotRisesKey, meKey, stockSplitsKey, useSend, useStockSplits } from '../../api/queries/admin'
import type { StockSplitRow } from '../../api/types'
import { ReadFailure } from '../../components/ReadFailure'
import { EVENTS, kindText, ratioText } from '../../format/splits'
import styles from '../../styles/admin.module.css'
import { useConfirm } from './Confirm'
import { LotRises } from './LotRises'
import { Panel } from './Panel'
import { Problems } from './Problems'
import { KINDS, type NewSplit, type SplitStart, StockSplitForm } from './StockSplitForm'
import { NO_ROW, type Shown, rowMark, splitRow, useShownRow } from './shownRow'
import { WideTable } from './WideTable'

interface Edit {
  row: StockSplitRow
  split: NewSplit
}

const PATH = '/api/v1/admin/stock-splits'
const HOLDS =
  "Each stock's splits, bonuses, rights issues and demergers, each with its first day at the new price. Only a confirmed row changes a run."
const NONE_ENTERED = 'No split or bonus is entered, so no run leaves a day out for one.'
const CONFIRMS =
  'From then on a run of its futures or options puts its older share prices on minute candles back as they traded, and leaves out the contract month it falls in.'
const REFRESHED = [stockSplitsKey, ['market', 'underlyings'], lotRisesKey, meKey]
const WAIT = 'This can take half a minute.'
const WORKING = 'Working…'

function named(split: NewSplit | StockSplitRow) {
  const ratio = 'factor' in split ? `× ${split.factor} ${EVENTS[split.event]}` : ratioText(split)
  return `${ratio} of ${split.symbol}, first day ${split.first_day}`
}

function kindsOf(row: StockSplitRow) {
  return row.kind === null ? KINDS : [row.kind]
}

function seenOf({ first_day, new_shares, old_shares, kind, event }: StockSplitRow) {
  return { first_day, new_shares, old_shares, kind, ...(event ? { event } : {}) }
}

function emptyText(isPending: boolean, rows: StockSplitRow[]) {
  if (isPending) {
    return 'Reading the splits…'
  }
  return rows.length === 0 ? NONE_ENTERED : undefined
}

function stateOf(row: StockSplitRow) {
  if (row.confirmed_ts !== null) {
    return `Confirmed by ${row.confirmed_by?.username ?? 'a removed user'}`
  }
  return row.entered_by === null
    ? 'Proposed from the lots, not confirmed'
    : `Entered by ${row.entered_by.username}, not confirmed`
}

export function AdminStockSplitsRoute() {
  const { hash, state } = useLocation()
  return <AdminStockSplitsPage shown={{ row: hash, asked: state.asked }} />
}

export function AdminStockSplitsPage({ shown = NO_ROW }: { shown?: Shown }) {
  const splits = useStockSplits()
  useShownRow(shown, splits.data)
  const { ask, question } = useConfirm()
  const [editing, setEditing] = useState<StockSplitRow | null>(null)
  const [entered, setEntered] = useState(0)
  const [start, setStart] = useState<SplitStart | null>(null)
  const add = useSend<NewSplit, StockSplitRow>('POST', () => PATH, (split) => split, REFRESHED)
  const change = useSend<Edit, StockSplitRow>('PATCH', ({ row }) => `${PATH}/${row.id}`, ({ split }) => split, REFRESHED)
  const confirm = useSend<StockSplitRow, StockSplitRow>(
    'POST',
    (row) => `${PATH}/${row.id}/confirm`,
    seenOf,
    REFRESHED,
  )
  const remove = useSend<StockSplitRow, undefined>('DELETE', (row) => `${PATH}/${row.id}`, () => undefined, REFRESHED)
  function send(split: NewSplit) {
    if (editing) {
      ask(`Change it to a ${named(split)}.`, () =>
        change.mutate({ row: editing, split }, { onSuccess: () => setEditing(null) }),
      )
      return
    }
    ask(`Enter the ${named(split)}. It changes no run until it is confirmed.`, () =>
      add.mutate(split, { onSuccess: () => begin(null) }),
    )
  }
  function begin(from: SplitStart | null) {
    setEditing(null)
    setStart(from)
    setEntered((count) => count + 1)
  }
  function askToBegin(from: SplitStart) {
    if (editing === null) {
      begin(from)
      return
    }
    ask(`Leave the change of ${editing.symbol} on ${editing.first_day}, not saved, and start a row for ${from.symbol}.`, () => begin(from))
  }
  function askToConfirm(row: StockSplitRow) {
    const note = row.note === '' ? '' : ` Its note: ${row.note}`
    ask(`Confirm the ${named(row)}. ${CONFIRMS}${note}`, () =>
      confirm.mutate(row, { onError: () => void splits.refetch() }),
    )
  }
  const rows = splits.data?.items ?? []
  const work = [
    confirm.isPending && { does: 'Confirming', split: confirm.variables, id: confirm.variables.id },
    remove.isPending && { does: 'Removing', split: remove.variables, id: remove.variables.id },
    change.isPending && { does: 'Saving', split: change.variables.split, id: change.variables.row.id },
    add.isPending && { does: 'Entering', split: add.variables, id: null },
  ].find((each) => each !== false)
  const isBusy = work !== undefined
  return (
    <section className={styles.page} aria-label="Splits, bonuses and rights">
      <p className={styles.lead}>{HOLDS}</p>
      <ReadFailure what="The splits" query={splits} />
      <StockSplitForm
        key={editing ? `row-${editing.id}` : `new-${entered}`}
        row={editing}
        start={editing ? null : start}
        isBusy={isBusy}
        onSend={send}
        onCancel={() => setEditing(null)}
      />
      <LotRises shown={shown} isBusy={isBusy} onEnter={askToBegin} />
      <Problems error={add.error ?? change.error ?? confirm.error ?? remove.error} />
      <Panel
        title="Splits, bonuses and rights"
        count={<span role="status">{work && `${work.does} the ${named(work.split)}. ${WAIT}`}</span>}
      >
        <WideTable empty={emptyText(splits.isPending, rows)}>
          <thead>
            <tr>
              <th>Stock</th>
              <th>First day</th>
              <th>Ratio</th>
              <th>State</th>
              <th>Source</th>
              <th>Note</th>
              <th />
            </tr>
          </thead>
          <tbody>
            {rows.map((row) => (
              <tr key={row.id} {...rowMark(splitRow(row.id), shown)}>
                <td>{row.symbol}</td>
                <td>{row.first_day}</td>
                <td>{ratioText(row)}</td>
                <td>{work?.id === row.id ? WORKING : stateOf(row)}</td>
                <td>{row.source}</td>
                <td>{row.note}</td>
                <td>
                  {row.confirmed_ts === null && (
                    <>
                      {kindsOf(row).map((kind) => (
                        <button key={kind} type="button" disabled={isBusy} onClick={() => askToConfirm({ ...row, kind })}>
                          Confirm {row.symbol} {row.first_day} as a {kindText({ ...row, kind })}
                        </button>
                      ))}
                      <button type="button" disabled={isBusy} onClick={() => setEditing(row)}>
                        Edit {row.symbol} {row.first_day}
                      </button>
                    </>
                  )}
                  <button
                    type="button"
                    disabled={isBusy}
                    onClick={() =>
                      ask(`Remove the ${named(row)}. It will not be proposed again.`, () => remove.mutate(row))
                    }
                  >
                    Remove {row.symbol} {row.first_day}
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </WideTable>
      </Panel>
      {question}
    </section>
  )
}

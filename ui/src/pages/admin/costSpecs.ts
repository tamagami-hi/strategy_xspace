import { chargesKey, freezesKey, lotsKey, plansKey, sessionsKey } from '../../api/queries/admin'
import type { PlanRow } from '../../api/types'
import type {
  ChargeRow,
  FreezeRow,
  LotRow,
  NewCharge,
  NewFreeze,
  NewLot,
  NewPlan,
  NewSession,
  SessionRow,
} from '../../api/types/admin'
import { formatRupees } from '../../format/rupees'
import { type CostSpec, type Draft, type Field, listOf, listText } from './CostTable'

const EXCHANGES = ['NSE', 'BSE']
const LOT_KINDS = ['index_option', 'index_future', 'stock_future', 'stock_option', 'equity']
const CHARGE_KINDS = ['index_option', 'index_future', 'stock_future', 'stock_option', 'equity_intraday', 'equity_delivery']
const COMPONENTS = ['stt', 'stt_on_exercise', 'exchange_txn', 'sebi_fee', 'stamp_duty', 'ipft', 'clearing', 'gst']
const LEVIED_ON = [...COMPONENTS, 'brokerage']
const SIDES = ['buy', 'sell', 'both']
const BASES = ['premium_turnover', 'turnover', 'settlement_value', 'charges']
const SEGMENTS = ['fo', 'cm']
const FREEZE_KINDS = ['index_option', 'index_future', 'stock_future', 'stock_option']
const FLAT_FEE =
  'For a flat fee leave the percentage and the cap blank: an order pays the lesser of its fee and its percentage up to the cap, so a 0 in either charges nothing.'
const NOTE: Field = { name: 'note', label: 'Note' }

function text(draft: Draft, name: string) {
  return draft[name].trim()
}

function optional(draft: Draft, name: string) {
  return text(draft, name) || null
}

function whole(draft: Draft, name: string) {
  const typed = text(draft, name)
  return typed === '' ? null : Number(typed)
}

function paise(value: number | null) {
  return value === null ? '' : formatRupees(value)
}

export const LOTS: CostSpec<LotRow, NewLot> = {
  title: 'Lot sizes',
  enterLabel: 'Enter the lot size',
  formLabel: 'Enter a lot size',
  path: '/api/v1/admin/lot-sizes',
  queryKey: lotsKey,
  fields: [
    { name: 'underlying', label: 'Underlying', required: true },
    { name: 'instrument_kind', label: 'Instrument kind', choices: LOT_KINDS },
    { name: 'lot_size', label: 'Lot size', kind: 'whole', required: true },
    { name: 'first_expiry', label: 'First expiry', kind: 'date', required: true },
    NOTE,
  ],
  columns: [
    { key: 'underlying', header: 'Underlying', rem: 8, cell: (row) => row.underlying },
    { key: 'kind', header: 'Kind', rem: 8, cell: (row) => row.instrument_kind },
    { key: 'lot', header: 'Lot', rem: 5, cell: (row) => row.lot_size },
    { key: 'first_expiry', header: 'First expiry', rem: 7, cell: (row) => row.first_expiry },
  ],
  draft: (row) => ({
    underlying: row.underlying,
    instrument_kind: row.instrument_kind,
    lot_size: String(row.lot_size),
    first_expiry: row.first_expiry,
    note: row.note,
  }),
  input: (draft) => ({
    underlying: text(draft, 'underlying'),
    instrument_kind: draft.instrument_kind,
    lot_size: Number(text(draft, 'lot_size')),
    first_expiry: draft.first_expiry,
    note: optional(draft, 'note'),
  }),
  name: (row) => `${row.underlying} ${row.instrument_kind} from ${row.first_expiry}`,
  told: (input) => `${input.underlying} ${input.instrument_kind}, lot ${input.lot_size}, from ${input.first_expiry}`,
}

export const CHARGES: CostSpec<ChargeRow, NewCharge> = {
  title: 'Charges',
  enterLabel: 'Enter the charge',
  formLabel: 'Enter a charge',
  path: '/api/v1/admin/charges',
  queryKey: chargesKey,
  fields: [
    { name: 'exchange', label: 'Exchange', choices: EXCHANGES },
    { name: 'instrument_kind', label: 'Instrument kind', choices: CHARGE_KINDS },
    { name: 'component', label: 'Component', choices: COMPONENTS },
    { name: 'side', label: 'Side', choices: SIDES },
    { name: 'basis', label: 'Basis', choices: BASES },
    { name: 'rate_pct', label: 'Rate, %', required: true },
    { name: 'applies_to', label: 'Levied on', many: LEVIED_ON },
    { name: 'effective_from', label: 'From', kind: 'date', required: true },
    NOTE,
  ],
  columns: [
    { key: 'exchange', header: 'Exchange', rem: 6, cell: (row) => row.exchange },
    { key: 'kind', header: 'Kind', rem: 9.5, cell: (row) => row.instrument_kind },
    { key: 'component', header: 'Component', rem: 9.5, cell: (row) => row.component },
    { key: 'side', header: 'Side', rem: 4.5, cell: (row) => row.side },
    { key: 'basis', header: 'Basis', rem: 10, cell: (row) => row.basis },
    { key: 'rate', header: 'Rate', rem: 7, cell: (row) => `${row.rate_pct}%` },
    { key: 'applies_to', header: 'Levied on', rem: 14, text: 'wrap', cell: (row) => (row.applies_to ?? []).join(', ') },
    { key: 'from', header: 'From', rem: 7, cell: (row) => row.effective_from },
  ],
  draft: (row) => ({
    exchange: row.exchange,
    instrument_kind: row.instrument_kind,
    component: row.component,
    side: row.side,
    basis: row.basis,
    rate_pct: row.rate_pct,
    applies_to: listText(row.applies_to),
    effective_from: row.effective_from,
    note: row.note,
  }),
  input: (draft) => {
    const applies = listOf(draft.applies_to)
    return {
      exchange: draft.exchange,
      instrument_kind: draft.instrument_kind,
      component: draft.component,
      side: draft.side,
      basis: draft.basis,
      rate_pct: text(draft, 'rate_pct'),
      applies_to: applies.length > 0 ? applies : null,
      effective_from: draft.effective_from,
      note: optional(draft, 'note'),
    }
  },
  name: (row) => `${row.exchange} ${row.instrument_kind} ${row.component} on ${row.side} from ${row.effective_from}`,
  told: (input) =>
    `${input.exchange} ${input.instrument_kind} ${input.component} on ${input.side} at ${input.rate_pct}% from ${input.effective_from}`,
}

export const SESSIONS: CostSpec<SessionRow, NewSession> = {
  title: 'Sessions',
  enterLabel: 'Enter the session',
  formLabel: 'Enter a session',
  path: '/api/v1/admin/sessions',
  queryKey: sessionsKey,
  fields: [
    { name: 'exchange', label: 'Exchange', choices: EXCHANGES },
    { name: 'segment', label: 'Segment', choices: SEGMENTS },
    { name: 'open', label: 'Open', kind: 'time', required: true },
    { name: 'close', label: 'Close', kind: 'time', required: true },
    { name: 'expiring_index_close', label: 'Close of an expiring index', kind: 'time' },
    { name: 'effective_from', label: 'From', kind: 'date', required: true },
    NOTE,
  ],
  columns: [
    { key: 'exchange', header: 'Exchange', rem: 6, cell: (row) => row.exchange },
    { key: 'segment', header: 'Segment', rem: 6, cell: (row) => row.segment },
    { key: 'open', header: 'Open', rem: 6, cell: (row) => row.open },
    { key: 'close', header: 'Close', rem: 6, cell: (row) => row.close },
    { key: 'expiring', header: 'Expiring index close', rem: 9, cell: (row) => row.expiring_index_close ?? '' },
    { key: 'from', header: 'From', rem: 7, cell: (row) => row.effective_from },
  ],
  draft: (row) => ({
    exchange: row.exchange,
    segment: row.segment,
    open: row.open,
    close: row.close,
    expiring_index_close: row.expiring_index_close ?? '',
    effective_from: row.effective_from,
    note: row.note,
  }),
  input: (draft) => ({
    exchange: draft.exchange,
    segment: draft.segment,
    open: draft.open,
    close: draft.close,
    expiring_index_close: optional(draft, 'expiring_index_close'),
    effective_from: draft.effective_from,
    note: optional(draft, 'note'),
  }),
  name: (row) => `${row.exchange} ${row.segment} from ${row.effective_from}`,
  told: (input) => `${input.exchange} ${input.segment} ${input.open} to ${input.close} from ${input.effective_from}`,
}

export const PLANS: CostSpec<PlanRow, NewPlan> = {
  title: 'Brokerage plans',
  enterLabel: 'Enter the plan',
  formLabel: 'Enter a brokerage plan',
  path: '/api/v1/admin/brokerage-plans',
  queryKey: plansKey,
  fields: [
    { name: 'name', label: 'Name', required: true },
    { name: 'instrument_kind', label: 'Instrument kind', choices: CHARGE_KINDS },
    { name: 'per_order_paise', label: 'Per order, paise', kind: 'whole' },
    { name: 'pct', label: 'Percentage of turnover, %' },
    { name: 'cap_paise', label: 'Cap per order, paise', kind: 'whole' },
    { name: 'effective_from', label: 'From', kind: 'date', required: true },
    NOTE,
  ],
  help: FLAT_FEE,
  columns: [
    { key: 'name', header: 'Name', rem: 10, cell: (row) => row.name },
    { key: 'kind', header: 'Kind', rem: 9.5, cell: (row) => row.instrument_kind },
    { key: 'per_order', header: 'Per order', rem: 6, cell: (row) => paise(row.per_order_paise) },
    { key: 'pct', header: '%', rem: 4.5, cell: (row) => row.pct ?? '' },
    { key: 'cap', header: 'Cap', rem: 6, cell: (row) => paise(row.cap_paise) },
    { key: 'from', header: 'From', rem: 7, cell: (row) => row.effective_from },
  ],
  draft: (row) => ({
    name: row.name,
    instrument_kind: row.instrument_kind,
    per_order_paise: row.per_order_paise === null ? '' : String(row.per_order_paise),
    pct: row.pct ?? '',
    cap_paise: row.cap_paise === null ? '' : String(row.cap_paise),
    effective_from: row.effective_from,
    note: row.note,
  }),
  input: (draft) => ({
    name: text(draft, 'name'),
    instrument_kind: draft.instrument_kind,
    per_order_paise: whole(draft, 'per_order_paise'),
    pct: optional(draft, 'pct'),
    cap_paise: whole(draft, 'cap_paise'),
    effective_from: draft.effective_from,
    note: optional(draft, 'note'),
  }),
  name: (row) => row.name,
  told: (input) => `the plan ${input.name} for ${input.instrument_kind} from ${input.effective_from}`,
}

export const FREEZES: CostSpec<FreezeRow, NewFreeze> = {
  title: 'Freeze quantities',
  enterLabel: 'Enter the freeze quantity',
  formLabel: 'Enter a freeze quantity',
  path: '/api/v1/admin/freeze-quantities',
  queryKey: freezesKey,
  fields: [
    { name: 'underlying', label: 'Underlying', required: true },
    { name: 'instrument_kind', label: 'Instrument kind', choices: FREEZE_KINDS },
    { name: 'freeze_qty', label: 'Freeze quantity, units', kind: 'whole', required: true },
    { name: 'effective_from', label: 'From', kind: 'date', required: true },
    NOTE,
  ],
  help: 'An order above its freeze quantity pays brokerage on each slice; with no row in force, brokerage counts one order and shows as at least. Rows read from NSE\'s contract file name the file in Source; a row entered here names who entered it, and the import never changes it.',
  columns: [
    { key: 'underlying', header: 'Underlying', rem: 8, cell: (row) => row.underlying },
    { key: 'kind', header: 'Kind', rem: 9.5, cell: (row) => row.instrument_kind },
    { key: 'freeze', header: 'Freeze', rem: 6, cell: (row) => row.freeze_qty.toLocaleString('en-IN') },
    { key: 'from', header: 'From', rem: 7, cell: (row) => row.effective_from },
  ],
  draft: (row) => ({
    underlying: row.underlying,
    instrument_kind: row.instrument_kind,
    freeze_qty: String(row.freeze_qty),
    effective_from: row.effective_from,
    note: row.note,
  }),
  input: (draft) => ({
    underlying: text(draft, 'underlying'),
    instrument_kind: draft.instrument_kind,
    freeze_qty: Number(text(draft, 'freeze_qty')),
    effective_from: draft.effective_from,
    note: optional(draft, 'note'),
  }),
  name: (row) => `${row.underlying} ${row.instrument_kind} from ${row.effective_from}`,
  told: (input) => `${input.underlying} ${input.instrument_kind}, freeze ${input.freeze_qty}, from ${input.effective_from}`,
}

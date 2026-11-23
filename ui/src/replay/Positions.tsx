import type { ReplayPnl, ReplayPosition } from '../api/types/replay'
import { counted } from '../format/counts'
import { formatRupees } from '../format/rupees'
import { known } from '../format/unknown'
import { InstrumentName } from '../chain/InstrumentName'
import styles from '../styles/replay.module.css'
import { type Tone, toneOf } from './tone'

const HEADERS = ['Leg', 'Instrument', 'Qty', 'Average', 'LTP', 'P&L']

function money(paise: number | null | undefined) {
  return paise === undefined ? '' : known(paise, formatRupees)
}

function Tile({ label, value, basis, tone }: { label: string; value: string; basis?: string; tone?: Tone }) {
  return (
    <div role="group" aria-label={label} className={styles.tile}>
      <span className={styles.label}>{label}</span>
      <strong className={styles.value} data-tone={tone}>
        {value}
      </strong>
      {basis && <span className={styles.basis}>{basis}</span>}
    </div>
  )
}

function percentageText(pnl: ReplayPnl | null) {
  if (!pnl) {
    return ''
  }
  return pnl.slippage_pct_paise === null ? 'unset' : formatRupees(pnl.slippage_pct_paise)
}

function chargesBasis(fills: number, plan: string | null) {
  return `${counted(fills, 'fills')} · ${plan === null ? 'excl. brokerage' : `brokerage by ${plan}`}`
}

export function Positions({
  positions,
  pnl,
  fills,
  plan = null,
}: {
  positions: ReplayPosition[]
  pnl: ReplayPnl | null
  fills: number
  plan?: string | null
}) {
  return (
    <section className={styles.panel} aria-label="Positions and P&L">
      <h2>Positions and P&amp;L</h2>
      <div className={styles.tiles}>
        <Tile label="Realised" value={money(pnl?.realised_paise)} tone={toneOf(pnl?.realised_paise)} />
        <Tile label="Unrealised" value={money(pnl?.unrealised_paise)} tone={toneOf(pnl?.unrealised_paise)} />
        <Tile label="Charges" value={money(pnl?.charges_paise)} basis={chargesBasis(fills, plan)} />
        <Tile label="Measured slippage" value={money(pnl?.slippage_paise)} />
        <Tile label="Percentage slippage" value={percentageText(pnl)} basis="moves no decision" />
      </div>
      <p className={styles.note}>The replay does not say whether its cost rows are verified.</p>
      <div className={styles.scroller}>
        <table aria-label="Positions" className={styles.table}>
          <thead>
            <tr>
              {HEADERS.map((header) => (
                <th key={header}>{header}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {positions.map((row) => (
              <tr key={`${row.leg}-${row.security_id}`}>
                <td>{row.leg}</td>
                <td>
                  <InstrumentName id={row.security_id} />
                </td>
                <td>{row.qty}</td>
                <td>{money(row.avg_paise)}</td>
                <td>{money(row.ltp_paise)}</td>
                <td data-tone={toneOf(row.pnl_paise)}>{money(row.pnl_paise)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  )
}

import type { ReplayPnl } from '../api/types/replay'
import { counted } from '../format/counts'
import { formatRupees } from '../format/rupees'
import { known } from '../format/unknown'
import styles from '../styles/replayPanel.module.css'
import { type Tone, toneOf } from './tone'

function money(paise: number | null | undefined) {
  return paise === undefined ? '' : known(paise, formatRupees)
}

function Figure({ label, value, basis, tone }: { label: string; value: string; basis?: string; tone?: Tone }) {
  return (
    <div role="group" aria-label={label} className={styles.figure}>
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

const FLOOR = 'no freeze quantity in force'

function brokerageText(plan: string | null, atLeast: boolean) {
  if (plan === null) {
    return 'excl. brokerage'
  }
  return atLeast ? `brokerage at least, by ${plan}: ${FLOOR}` : `brokerage by ${plan}`
}

function chargesBasis(fills: number, plan: string | null, atLeast: boolean) {
  return `${counted(fills, 'fills')} · ${brokerageText(plan, atLeast)}`
}

export function netSoFar(pnl: ReplayPnl | null): number | null | undefined {
  if (!pnl) {
    return undefined
  }
  const { realised_paise: realised, unrealised_paise: unrealised, charges_paise: charges, slippage_pct_paise: slippage } = pnl
  return realised === null || unrealised === null || charges === null ? null : realised + unrealised - charges - (slippage ?? 0)
}

function netBasis(pnl: ReplayPnl | null, plan: string | null) {
  const taken = typeof pnl?.slippage_pct_paise === 'number' ? 'after charges and slippage %' : 'after charges'
  if (plan === null) {
    return `${taken}, excl. brokerage`
  }
  return pnl?.brokerage_at_least === true ? `at most, ${taken}` : taken
}

export function PnlCard({ pnl, fills, plan }: { pnl: ReplayPnl | null; fills: number; plan: string | null }) {
  const net = netSoFar(pnl)
  return (
    <div className={styles.pnl}>
      <div role="group" aria-label="Net so far" className={styles.net}>
        <span className={styles.label}>Net so far</span>
        <strong className={styles.netValue} data-tone={toneOf(net)}>
          {money(net)}
        </strong>
        <span className={styles.basis}>{netBasis(pnl, plan)}</span>
      </div>
      <div className={styles.figures}>
        <Figure label="Realised" value={money(pnl?.realised_paise)} tone={toneOf(pnl?.realised_paise)} />
        <Figure label="Unrealised" value={money(pnl?.unrealised_paise)} tone={toneOf(pnl?.unrealised_paise)} />
        <Figure label="Charges" value={money(pnl?.charges_paise)} basis={chargesBasis(fills, plan, pnl?.brokerage_at_least === true)} />
      </div>
    </div>
  )
}

export function Slippage({ pnl }: { pnl: ReplayPnl | null }) {
  return (
    <div className={styles.slippage}>
      <Figure label="Measured slippage" value={money(pnl?.slippage_paise)} />
      <Figure label="Percentage slippage" value={percentageText(pnl)} basis="moves no decision" />
      <p className={styles.small}>The replay does not say whether its cost rows are verified.</p>
    </div>
  )
}

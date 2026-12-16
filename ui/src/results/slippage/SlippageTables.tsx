import type { SlippageFigures, SlippageHour, SlippageLeg, SlippageWorst } from '../../api/types/slippage'
import { InstrumentName } from '../../chain/InstrumentName'
import { instrumentName } from '../../format/instrument'
import { istSeconds } from '../../format/time'
import styles from '../../styles/results.module.css'
import { money } from '../tradeColumns'
import { hourName } from './SlippageCharts'
import { shareText } from './slippageTiles'

const FIGURES = ['Fills', 'Measured slippage', 'Spread', 'Delay', 'Share of premium', 'The percentage takes']

function sideName(side: 'buy' | 'sell') {
  return side === 'sell' ? 'sold' : 'bought'
}

function FigureCells({ row }: { row: SlippageFigures }) {
  return (
    <>
      <td>{row.fills}</td>
      <td>{money(row.slippage_paise)}</td>
      <td>{money(row.spread_paise)}</td>
      <td>{money(row.delay_paise)}</td>
      <td>{shareText(row.share_of_premium)}</td>
      <td>{row.percentage_paise === null ? 'unset' : money(row.percentage_paise)}</td>
    </>
  )
}

function Head({ names }: { names: string[] }) {
  return (
    <thead>
      <tr>
        {names.map((name) => (
          <th key={name}>{name}</th>
        ))}
      </tr>
    </thead>
  )
}

export function LegTable({ rows }: { rows: SlippageLeg[] }) {
  return (
    <div className={styles.wide}>
      <table aria-label="Slippage by leg and side" className={styles.table}>
        <Head names={['Leg', 'Side', ...FIGURES]} />
        <tbody>
          {rows.map((row) => (
            <tr key={`${row.leg}-${row.side}`}>
              <td>{row.leg + 1}</td>
              <td>{sideName(row.side)}</td>
              <FigureCells row={row} />
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}

export function HourTable({ rows }: { rows: SlippageHour[] }) {
  return (
    <div className={styles.wide}>
      <table aria-label="Slippage by time of day" className={styles.table}>
        <Head names={['Hour, IST', ...FIGURES]} />
        <tbody>
          {rows.map((row) => (
            <tr key={row.hour}>
              <td>{hourName(row.hour)}</td>
              <FigureCells row={row} />
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}

const WORST = [
  'Date',
  'Time',
  'Instrument',
  'Leg',
  'Fill',
  'Quantity',
  'Seen',
  'Touch at decision',
  'Filled',
  'Measured slippage',
  'Spread',
  'Delay',
  'Share of premium',
]

export function WorstTable({ rows }: { rows: SlippageWorst[] }) {
  return (
    <div className={styles.wide}>
      <table aria-label="The worst fills" className={styles.table}>
        <Head names={WORST} />
        <tbody>
          {rows.map((row) => (
            <tr key={row.fill_id}>
              <td>{row.date}</td>
              <td>{istSeconds(row.ts)}</td>
              <td>{row.instrument ? instrumentName(row.instrument) : <InstrumentName instrumentKey={row.key} />}</td>
              <td>{row.leg + 1}</td>
              <td>{`${row.side} to ${row.opens ? 'enter' : 'exit'}`}</td>
              <td>{row.quantity}</td>
              <td>{money(row.decision_ltp_paise)}</td>
              <td>{money(row.decision_touch_paise)}</td>
              <td>{money(row.fill_price_paise)}</td>
              <td>{money(row.slippage_paise)}</td>
              <td>{money(row.spread_paise)}</td>
              <td>{money(row.delay_paise)}</td>
              <td>{shareText(row.share_of_premium)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}

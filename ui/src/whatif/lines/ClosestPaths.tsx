import { useChartTheme } from '../../charts/chartTheme'
import type { PictureAnswer, RankedPaths, WhatIfPaise } from '../../api/types/whatif'
import { UNKNOWN } from '../../format/unknown'
import styles from '../../styles/whatIfLines.module.css'
import { slotsOf } from '../charts/closest'
import { closestLook } from '../charts/paint'
import { lifted, useLifted } from '../lifted'
import type { WhatIfPartProps } from '../part'
import { ONWARD, SO_FAR, closeCountText, closestSince, whyNotRanked } from './closestWords'
import { levelText } from './figureText'
import { LookSample } from './LineSample'

const PAISE_PER_POINT = 100
const COLUMNS = ['Rank', 'Line', 'Average gap', 'Largest gap', 'Now', 'At the close']
const POINTS = new Intl.NumberFormat('en-IN', { minimumFractionDigits: 1, maximumFractionDigits: 1 })
const SIGNED = new Intl.NumberFormat('en-IN', { minimumFractionDigits: 1, maximumFractionDigits: 1, signDisplay: 'exceptZero' })

function pointsIn(format: Intl.NumberFormat, paise: WhatIfPaise) {
  return paise === null ? UNKNOWN : format.format(paise / PAISE_PER_POINT).replace('-', '−')
}

function rowsOf({ closest }: RankedPaths, { charts }: PictureAnswer) {
  const lists = charts.find(({ of }) => of === 'spot')?.ranked ?? []
  return closest.map((each, at) => ({ ...each, close: lists[at]?.at(-1) ?? null }))
}

function Rows({ ranked, picture }: { ranked: RankedPaths; picture: PictureAnswer }) {
  const theme = useChartTheme()
  const above = useLifted()
  const slots = slotsOf(ranked)
  const down = () => lifted.put(null)
  return rowsOf(ranked, picture).map((row) => (
    <tr
      key={row.path}
      tabIndex={0}
      data-lifted={row.path === above || undefined}
      onPointerEnter={() => lifted.put(row.path)}
      onPointerLeave={down}
      onFocus={() => lifted.put(row.path)}
      onBlur={down}
    >
      <th scope="row">{row.rank}</th>
      <td>
        <LookSample look={{ ...closestLook(slots.get(row.path) ?? 0, theme), rem: 0.1875 }} />
      </td>
      <td>{pointsIn(POINTS, row.average_gap_paise)}</td>
      <td>{pointsIn(POINTS, row.largest_gap_paise)}</td>
      <td>{pointsIn(SIGNED, row.now_paise)}</td>
      <td>{levelText(row.close)}</td>
    </tr>
  ))
}

export function ClosestPaths({ picture, session }: WhatIfPartProps) {
  const ranked = picture?.ranked ?? null
  if (picture === null || ranked === null) {
    return null
  }
  const why = whyNotRanked(ranked)
  const count = closeCountText(ranked, picture.paths, session.underlying)
  return (
    <section className={styles.figures}>
      <h3 className={styles.closestTitle}>{closestSince(ranked)}</h3>
      {why !== null && <p>{why}</p>}
      {count !== null && <p>{count}</p>}
      {ranked.closest.length > 0 && (
        <table className={`${styles.table} ${styles.closest}`} aria-label="Closest paths">
          <thead>
            <tr>
              {COLUMNS.map((name) => (
                <th key={name} scope="col">
                  {name}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            <Rows ranked={ranked} picture={picture} />
          </tbody>
        </table>
      )}
      {ranked.closest.length > 0 && <p className={styles.note}>{ONWARD}</p>}
      <p className={styles.note}>{SO_FAR}</p>
    </section>
  )
}

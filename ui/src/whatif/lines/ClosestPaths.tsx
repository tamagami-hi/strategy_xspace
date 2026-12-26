import { useChartTheme } from '../../charts/chartTheme'
import type { PictureAnswer, RankedPaths, WhatIfPaise } from '../../api/types/whatif'
import { useDaySeries } from '../../replay/charts/useDaySeries'
import styles from '../../styles/whatIfLines.module.css'
import { slotsOf } from '../charts/closest'
import { realDay } from '../charts/levels'
import { closestLook } from '../charts/paint'
import { lifted, useLifted } from '../lifted'
import type { WhatIfPartProps } from '../part'
import { HOW_WELL, NONE_IS_NEAR, closestSince, whyNoScore } from './closestWords'
import { levelText, pointsText } from './figureText'
import { LookSample } from './LineSample'

const PAISE_PER_RUPEE = 100
const COLUMNS = ['Rank', 'Line', 'Score', 'From the market', 'At the close']

function useMarketAt({ session }: WhatIfPartProps, ts: number | null): WhatIfPaise {
  const { data } = useDaySeries(session, { kind: 'spot' })
  const level = data === undefined || ts === null ? null : realDay(data, ts, { closes: ts }).levels[0]
  return level === null ? null : Math.round(level * PAISE_PER_RUPEE)
}

function rowsOf({ closest, since_ts: since, scored_ts: scored }: RankedPaths, { charts, step_ms: step }: PictureAnswer, market: WhatIfPaise) {
  const lists = charts.find(({ of }) => of === 'spot')?.ranked ?? []
  return closest.map((each, at) => {
    const values = lists[at] ?? []
    const now = scored === null ? null : (values[(scored - since) / step] ?? null)
    return { ...each, away: now === null || market === null ? null : now - market, close: values[values.length - 1] ?? null }
  })
}

function Rows({ ranked, picture, market }: { ranked: RankedPaths; picture: PictureAnswer; market: WhatIfPaise }) {
  const theme = useChartTheme()
  const above = useLifted()
  const slots = slotsOf(ranked)
  const down = () => lifted.put(null)
  return rowsOf(ranked, picture, market).map(({ path, rank, score, away, close }) => (
    <tr
      key={path}
      tabIndex={0}
      data-lifted={path === above || undefined}
      onPointerEnter={() => lifted.put(path)}
      onPointerLeave={down}
      onFocus={() => lifted.put(path)}
      onBlur={down}
    >
      <th scope="row">{rank}</th>
      <td>
        <LookSample look={{ ...closestLook(slots.get(path) ?? 0, theme), rem: 0.1875 }} />
      </td>
      <td>{score}</td>
      <td>{pointsText(away, close)}</td>
      <td>{levelText(close)}</td>
    </tr>
  ))
}

export function ClosestPaths(props: WhatIfPartProps) {
  const { picture } = props
  const ranked = picture?.ranked ?? null
  const market = useMarketAt(props, ranked?.scored_ts ?? null)
  if (picture === null || ranked === null) {
    return null
  }
  const why = whyNoScore(ranked)
  return (
    <section className={styles.figures}>
      <h3 className={styles.closestTitle}>{closestSince(ranked)}</h3>
      {why === null ? (
        <>
          {ranked.one_is_near === false && <p>{NONE_IS_NEAR}</p>}
          <table className={`${styles.table} ${styles.closest}`} aria-label="Closest so far">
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
              <Rows ranked={ranked} picture={picture} market={market} />
            </tbody>
          </table>
        </>
      ) : (
        <p>{why}</p>
      )}
      <p className={styles.note}>{HOW_WELL}</p>
    </section>
  )
}

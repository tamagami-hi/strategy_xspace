import type { ReactNode } from 'react'
import type { Metrics } from '../../api/types'
import { Card } from '../../components/Card'
import styles from '../../styles/results.module.css'
import { TileGrid } from '../Tiles'
import { ENGINE_SECTIONS } from '../categories'
import { type TileBasis, metricTiles } from '../tileViews'

export function AllFigures({ metrics, basis, children }: { metrics: Metrics | undefined; basis: TileBasis; children: ReactNode }) {
  return (
    <section aria-label="All figures" className={styles.section}>
      {metrics &&
        ENGINE_SECTIONS.map((section) => (
          <Card key={section.title} title={section.title} description={section.about}>
            <TileGrid label={section.title} views={metricTiles(section.lines, metrics, basis)} />
          </Card>
        ))}
      {children}
    </section>
  )
}

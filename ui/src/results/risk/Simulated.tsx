import type { AnalysisReport } from '../../api/types/analyses'
import { Card } from '../../components/Card'
import { type Suite, SuiteFigures } from '../Suite'
import { TileGrid, type TileView } from '../Tiles'
import { SIMULATED_CHARTS } from '../placedCharts'
import { plainRange, plainValue } from './likely'

const RUIN = 'montecarlo.days.ruin'
const LINES = [
  ['montecarlo.days.final_pnl', 'Net profit, the middle case'],
  ['montecarlo.days.max_drawdown', 'Biggest fall, the middle case'],
  ['montecarlo.days.loss_streak', 'Losing days in a row, the middle case'],
  [RUIN, 'Chance of losing all the capital'],
] as const

function viewsOf(items: AnalysisReport['items']): TileView[] {
  return LINES.flatMap(([key, label]) => {
    const item = items[key]
    if (item === undefined) {
      return []
    }
    const range = plainRange(item)
    return [{ label, value: plainValue(item), sample: range === null || key === RUIN ? '' : `9 times in 10, ${range}` }]
  })
}

export function Simulated({ report, suite }: { report: AnalysisReport; suite: Suite }) {
  const views = viewsOf(report.items)
  if (views.length === 0) {
    return null
  }
  return (
    <Card
      title="What a bad stretch could look like"
      description="A simulation: this run's own days drawn again in random blocks, many times over. It shows what the same days could have done, not what comes next."
    >
      <TileGrid label="What a bad stretch could look like" views={views} />
      <SuiteFigures suite={suite} names={SIMULATED_CHARTS} />
    </Card>
  )
}

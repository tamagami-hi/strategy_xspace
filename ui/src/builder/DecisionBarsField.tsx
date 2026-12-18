import styles from '../styles/builder.module.css'
import { HelpLine } from './Disclosure'
import { DECISION_BARS, type DecisionBars } from './decisionBars'
import type { Draft } from './draft'
import { Choose } from './fields'

const OPTIONS: readonly (readonly [DecisionBars, string])[] = [
  ['none', 'None: at the entry second'],
  ...DECISION_BARS.map((bars) => [bars, `${bars.replace('m', '')} minute bars`] as const),
]

interface BarsProps {
  draft: Draft
  update: (patch: Partial<Draft>) => void
}

export function DecisionBarsField({ draft, update }: BarsProps) {
  return (
    <>
      <div className={styles.row}>
        <Choose
          label="Decide entries on bars"
          value={draft.decideOnBars}
          options={OPTIONS}
          onChange={(decideOnBars) => update({ decideOnBars })}
          path="/timing/decide_on_bars"
        />
      </div>
      <HelpLine
        about="deciding entries on bars"
        short="Every entry waits for a bar's close and reads its close prices."
        rest="A per-second run builds bars of this length from its own seconds. The first entry, each re-entry, a lazy leg, a premium floor's wait and one position at a time's pick are decided only when a bar closes (an entry at 09:20 at the close of the 09:19 bar), on each strike's last traded price in the bar, with delta from Black-76 on those closes; a strike not traded in the bar is not priced. Orders still fill per second, and stops, targets and trails are judged every second. An ohlc or hybrid run takes only its own bar timeframe here. The selection price must be LTP."
      />
    </>
  )
}

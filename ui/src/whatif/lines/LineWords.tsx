import type { AddedLine, WhatIfOffer, WhatIfSetting } from '../../api/types/whatif'
import { countText } from '../../format/counts'
import styles from '../../styles/whatIfLines.module.css'
import { DRAWN_LINES, ONE_REAL_DAY, PUSHED, addedWords } from './words'

function reachedWords({ line_reached_by_paths: reached }: WhatIfSetting, { marks }: WhatIfOffer, paths: number | null) {
  return marks.paths !== true || reached === null || paths === null
    ? null
    : `${countText(reached)} of ${countText(paths)} paths come as near on their own.`
}

function Added({
  line,
  setting,
  offer,
  paths,
  asking,
  onRemove,
}: {
  line: AddedLine
  setting: WhatIfSetting
  offer: WhatIfOffer
  paths: number | null
  asking: boolean
  onRemove: () => void
}) {
  const reached = reachedWords(setting, offer, paths)
  return (
    <div>
      <dt>Added</dt>
      <dd>
        <p>{addedWords(line, offer.named_days)}</p>
        {setting.warnings.includes('line_is_pushed') && <p className={styles.warning}>{PUSHED}</p>}
        {reached !== null && <p>{reached}</p>}
        {line.kind === 'day' && <p className={styles.warning}>{ONE_REAL_DAY}</p>}
        <button type="button" aria-disabled={asking} onClick={asking ? undefined : onRemove}>
          Take it away
        </button>
      </dd>
    </div>
  )
}

export function LineWords(props: {
  setting: WhatIfSetting
  offer: WhatIfOffer
  paths: number | null
  asking: boolean
  onRemove: () => void
}) {
  const { line } = props.setting
  return (
    <dl className={styles.lines}>
      {DRAWN_LINES.map(([key, name, words]) => (
        <div key={key}>
          <dt>{name}</dt>
          <dd>{words}</dd>
        </div>
      ))}
      {line !== null && <Added {...props} line={line} />}
    </dl>
  )
}

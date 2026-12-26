import type { ReadingAnswer, SmilePoint } from '../../api/types/whatif'
import { useChartTheme } from '../../charts/chartTheme'
import { strikeText } from '../../format/strike'
import { istTime } from '../../format/time'
import { known } from '../../format/unknown'
import styles from '../../styles/whatIfWhy.module.css'
import { type Look, levelLook, lineLook } from '../charts/paint'
import { LookSample } from '../lines/LineSample'
import { ivText } from '../ivText'
import { whyMissing } from '../reasonWords'
import { type Frame, frameOf, pieces } from './smile'

type Curve = readonly SmilePoint[] | null

const SETTLING = 'Not shown: in the last half hour part of the settlement is known, and a volatility read from what is left is far too high.'
const WITH_ONE_OPTION = 'The smile is read with one option: choose a call or a put above.'

function Drawn({ name, curve, frame, look: { colour, rem, dash } }: { name: string; curve: Curve; frame: Frame; look: Look }) {
  const rems = dash.map((each) => `${each}rem`).join(' ')
  return (
    <g data-smile={name} data-dash={rems} style={{ stroke: colour, strokeWidth: `${rem}rem`, strokeDasharray: rems }}>
      {pieces(curve ?? [], frame).map((points) => (
        <polyline key={points} points={points} vectorEffect="non-scaling-stroke" />
      ))}
    </g>
  )
}

function ivAt(curve: Curve, strike: number) {
  return known(curve?.find((each) => each.strike_paise === strike)?.iv ?? null, ivText)
}

function Picture({ start, there, reading, atm, mark }: { start: Curve; there: Curve; reading: ReadingAnswer; atm: number | null; mark: string | null }) {
  const theme = useChartTheme()
  const frame = frameOf([start ?? [], there ?? []])
  const when = istTime(reading.ts)
  const looks = { start: levelLook('still', theme), there: { ...lineLook(reading.line, theme), dash: [] } }
  if (frame === null) {
    return <p className={styles.held}>No strike has a volatility here, so there is no smile.</p>
  }
  return (
    <figure className={styles.smile} aria-label={`The smile at the start and at ${when}`}>
      <figcaption>
        <span>
          <LookSample look={looks.start} />
          At the start
        </span>
        <span>
          <LookSample look={looks.there} />
          {`At ${when}, ${reading.line === 'real' ? 'real day' : `${reading.line} line`}`}
        </span>
      </figcaption>
      <div className={styles.levels}>
        <span>{ivText(frame.high)}</span>
        <span>{ivText(frame.low)}</span>
      </div>
      <div className={styles.plot}>
        {mark !== null && <span className={styles.mark}>{mark}</span>}
        <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
          <Drawn name="start" curve={start} frame={frame} look={looks.start} />
          <Drawn name="there" curve={there} frame={frame} look={looks.there} />
        </svg>
      </div>
      <div className={styles.strikes}>
        <span>{strikeText(frame.first)}</span>
        <span>{strikeText(frame.last)}</span>
      </div>
      {atm !== null && <p>{`At ${strikeText(atm)}: ${ivAt(start, atm)} at the start, ${ivAt(there, atm)} at ${when}.`}</p>}
    </figure>
  )
}

export function SmileChart({ reading, atm, mark }: { reading: ReadingAnswer; atm: number | null; mark: string | null }) {
  const { smile, missing, ts } = reading
  if (smile === undefined) {
    return <p className={styles.small}>{WITH_ONE_OPTION}</p>
  }
  if (smile === null) {
    return <p className={styles.held}>{missing.smile === 'part_of_the_settlement_is_known' ? SETTLING : `The smile is not known: ${whyMissing(missing, 'smile')}.`}</p>
  }
  return (
    <>
      <Picture start={smile.start} there={smile.there} reading={reading} atm={atm} mark={mark} />
      {smile.start === null && <p className={styles.small}>The smile at the start is not known: {whyMissing(missing, 'smile.start')}.</p>}
      {smile.there === null && <p className={styles.small}>{`The smile at ${istTime(ts)} is not known: ${whyMissing(missing, 'smile.there')}.`}</p>}
    </>
  )
}

import type { PictureAnswer, ReadingAnswer, WhatIfLineName } from '../../api/types/whatif'
import { ReadFailure } from '../../components/ReadFailure'
import { istTime } from '../../format/time'
import { UNKNOWN, known } from '../../format/unknown'
import styles from '../../styles/whatIfWhy.module.css'
import { LINE_NAMES } from '../greekMeasures'
import { LineSample } from '../lines/LineSample'
import { whyMissing } from '../reasonWords'
import { STRADDLE } from '../useContract'
import { useReading } from '../useReading'

const HOW_FAR = 'How many times what the options priced each line moved:'
const FAR = 'The two lie further apart than on 95 of 100 past days: then the options know of something history does not.'
const FAR_UNKNOWN = `Whether the two lie far apart for a past day is ${UNKNOWN}.`

function percent(value: number) {
  return `${value.toFixed(2)}%`
}

function expectedText({ minute_ts: minute, expected }: PictureAnswer) {
  const { options_percent: options, half_of_the_paths_percent: half } = expected
  const from = istTime(minute)
  return [
    options === null ? `What the options price from ${from} to the close is ${UNKNOWN}.` : `From ${from} the options price ±${percent(options)} to the close.`,
    half === null ? `How far half of the paths stay is ${UNKNOWN}.` : `Half of the paths stay within ±${percent(half)}.`,
  ].join(' ')
}

function cameText({ priced_in: priced, missing }: ReadingAnswer) {
  if (priced === null) {
    return { times: UNKNOWN, says: `Not known: ${whyMissing(missing, 'priced_in')}.` }
  }
  const { times, moved_percent: moved, priced_percent: options } = priced
  return {
    times: known(times, (value) => `${value.toFixed(1)} times`),
    says: `Moved ${known(moved, percent)}; the options priced ${known(options, percent)}.`,
  }
}

function Came({ replay, picture, line, isInView }: { replay: string; picture: PictureAnswer; line: WhatIfLineName; isInView: boolean }) {
  const query = useReading({ replay, version: picture.version, line, ts: picture.minute_ts, contract: STRADDLE }, isInView)
  const came = query.data && cameText(query.data)
  return (
    <li>
      <h4>
        <LineSample name={line} />
        {LINE_NAMES[line]}
      </h4>
      <strong>{came?.times}</strong>
      {came && <small>{came.says}</small>}
      <ReadFailure what="What came" query={query} />
    </li>
  )
}

export function PricedIn({ replay, picture, offered, isInView }: { replay: string; picture: PictureAnswer; offered: readonly WhatIfLineName[]; isInView: boolean }) {
  const isFar = picture.expected.further_apart_than_95_of_100_days
  return (
    <>
      <p>{expectedText(picture)}</p>
      {isFar === true && <p className={styles.held}>{FAR}</p>}
      {isFar === null && <p className={styles.small}>{FAR_UNKNOWN}</p>}
      <p>{HOW_FAR}</p>
      <ul className={styles.came}>
        {offered.map((line) => (
          <Came key={line} replay={replay} picture={picture} line={line} isInView={isInView} />
        ))}
      </ul>
    </>
  )
}

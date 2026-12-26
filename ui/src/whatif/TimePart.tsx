import { useEffect, useMemo } from 'react'
import type { PictureAnswer, ReadingAnswer } from '../api/types/whatif'
import { ReadFailure } from '../components/ReadFailure'
import { istTime } from '../format/time'
import styles from '../styles/whatIfTime.module.css'
import { GreeksTable } from './GreeksTable'
import { PeakPart } from './PeakPart'
import { TimeTakes } from './TimeTakes'
import type { NamedLevel } from './charts/levels'
import { type LevelsByChart, chartLevels } from './levels'
import type { WhatIfPartProps } from './part'
import { whyWithheld } from './peakWords'
import { whyMissing } from './reasonWords'
import { contractName, useContract } from './useContract'
import { usePointed } from './usePointed'
import { useReading } from './useReading'

const OWNER = 'time'
const NO_LEVELS: LevelsByChart = {}
const SPOT = 'spot'

function minuteOnTheLines(pointed: number | null, picture: PictureAnswer | null) {
  return pointed !== null && picture !== null && pointed >= picture.minute_ts && pointed <= picture.closes_ts ? pointed : null
}

function stillLine({ time }: ReadingAnswer): NamedLevel[] {
  return time?.trusted === true ? [{ id: 'still', words: 'If nothing moves', look: 'still', paise: time.if_nothing_moves }] : []
}

function peakLine({ peak, contract }: ReadingAnswer): NamedLevel[] {
  if (peak === null || peak.highest.paise === null || whyWithheld(peak, contract) !== null) {
    return []
  }
  const { paise, ts } = peak.highest
  return [{ id: 'peak', words: `Peak ${istTime(ts)}`, look: 'peak', paise, from: ts }]
}

function againLine({ peak }: ReadingAnswer, from: number): NamedLevel[] {
  const level = peak?.level_to_see_it_again_paise ?? null
  return level === null ? [] : [{ id: 'peak again', words: 'Peak again', look: 'peak', paise: level, from }]
}

function levelsOf(reading: ReadingAnswer | undefined, picture: PictureAnswer | null): LevelsByChart {
  if (reading === undefined || reading.version !== picture?.version) {
    return NO_LEVELS
  }
  return { [reading.contract]: [...stillLine(reading), ...peakLine(reading)], [SPOT]: againLine(reading, picture.minute_ts) }
}

function useLevels(reading: ReadingAnswer | undefined, picture: PictureAnswer | null) {
  const levels = useMemo(() => levelsOf(reading, picture), [reading, picture])
  useEffect(() => chartLevels.put(OWNER, levels), [levels])
  useEffect(() => () => chartLevels.drop(OWNER), [])
}

export function TimePart({ session, offer, setting, picture, shown }: WhatIfPartProps) {
  const { contract, offered, choose } = useContract(setting, shown)
  const minute = minuteOnTheLines(usePointed(), picture)
  const asked = picture && { replay: session.id, version: picture.version, line: 'normal' as const, ts: minute ?? picture.minute_ts, contract }
  const query = useReading(asked)
  const reading = query.data
  useLevels(reading, picture)
  return (
    <div className={styles.part}>
      <label className={styles.choice}>
        <span>For</span>
        <select value={contract} onChange={(event) => choose(event.target.value)}>
          {offered.map((each) => (
            <option key={each} value={each}>
              {contractName(each, session.underlying)}
            </option>
          ))}
        </select>
      </label>
      {picture === null && <p className={styles.held}>What time takes is read with the first picture.</p>}
      <ReadFailure what="What time takes" query={query} />
      {reading && (
        <>
          {reading.time === null ? (
            <p className={styles.held}>What time takes is not known: {whyMissing(reading.missing, 'time')}.</p>
          ) : (
            <TimeTakes time={reading.time} lot={reading.lot_units} offer={offer} setting={setting} />
          )}
          <GreeksTable reading={reading} isPointed={minute !== null} setting={setting} />
          <PeakPart peak={reading.peak} contract={reading.contract} setting={setting} reason={reading.missing.peak} />
        </>
      )}
    </div>
  )
}

import { useReport } from '../api/queries/analyses'
import styles from '../styles/results.module.css'
import { type Read, WorkItOut } from './ReadGroup'

const VOLATILITY = 'attribution.vega'
const OUR_OWN = 'own'
const OURS =
  "On the days of minute candles the volatility is our own, from each minute's close, whatever IV the run itself was given."
const BEFORE =
  'This split was made before the volatility of candle days was always our own: on those days it stands on the IV form the run was given.'

function holdsMinutes(sources: unknown) {
  return typeof sources === 'object' && sources !== null && 'minutes' in sources
}

export function MinutesIv({ id, read }: { id: string; read: Read }) {
  const params = useReport(id).data?.items[VOLATILITY]?.params
  if (!holdsMinutes(params?.sources)) {
    return null
  }
  return params?.minutes_iv === OUR_OWN ? <p className={styles.note}>{OURS}</p> : <WorkItOut read={read} text={BEFORE} />
}

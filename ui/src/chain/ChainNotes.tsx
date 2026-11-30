import type { Chain } from '../api/types/market'
import { counted } from '../format/counts'
import { formatRupees } from '../format/rupees'
import { known } from '../format/unknown'
import styles from '../styles/chain.module.css'
import { money } from './ChainCells'
import { unknownCauses } from './greeksUnknown'
import type { MaxPain } from './maxPain'

function shadeText(spot: number | null) {
  if (spot === null) {
    return 'Calls left, puts right. The spot is unknown at this second, so nothing is shaded in the money.'
  }
  return `Calls left, puts right. In the money at the spot ${formatRupees(spot)}: calls below it shaded green, puts above it shaded red.`
}

function painText({ strikePaise, read, leftOut }: MaxPain) {
  const left = leftOut === 0 ? '' : `; ${counted(leftOut, 'strikes')} left out, their open interest unknown`
  if (read === 0) {
    return 'Max pain unknown: no strike has its open interest known on both sides.'
  }
  if (strikePaise === null) {
    return `Max pain unknown: no open interest on the ${counted(read, 'strikes')} read${left}.`
  }
  const at = formatRupees(strikePaise)
  return `Max pain ${at}: where option holders would be paid least at expiry, from the open interest of ${counted(read, 'strikes')}${left}.`
}

export function ChainNotes({ chain, pain }: { chain: Chain; pain: MaxPain }) {
  const causes = unknownCauses(chain)
  return (
    <>
      <p className={styles.note}>
        Forward {money(chain.forward_paise)}, spot {money(chain.spot_paise)}, expiry {known(chain.expiry, String)}
      </p>
      <p className={styles.note}>{shadeText(chain.spot_paise)}</p>
      <p className={styles.note}>{painText(pain)}</p>
      {causes && <p className={styles.note}>{causes}</p>}
    </>
  )
}

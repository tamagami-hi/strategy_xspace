import { Link } from '@tanstack/react-router'
import type { NewestRate, RateImportBrief } from '../../api/types/admin'
import { countText, counted } from '../../format/counts'
import { percentOfPpb } from '../../format/numbers'
import styles from '../../styles/admin.module.css'
import { importFailedText } from './RateImport'

function ageText(days: number) {
  if (days === 0) {
    return 'today'
  }
  return `${counted(days, 'days')} ago`
}

export function rateText(rate: NewestRate) {
  const imported = rate.source === 'rbi_import' ? `, from the RBI import${rate.verified ? '' : ', unverified'}` : ''
  return `${percentOfPpb(rate.rate_ppb)}% from ${rate.effective_from}${imported}, entered ${ageText(rate.age_days)}`
}

export function openText(open: number) {
  return `${countText(open)} open against RBI's figures`
}

function ImportLine({ brief }: { brief: RateImportBrief }) {
  if (!brief.configured) {
    return <p>The rate import is not configured</p>
  }
  if (brief.last?.status === 'failed') {
    return (
      <p role="alert" className={styles.problem}>
        The last import {importFailedText(brief.last.finished_ts, brief.last.error)}
      </p>
    )
  }
  if (brief.open > 0) {
    return <p className={styles.problem}>{openText(brief.open)}</p>
  }
  return <p>RBI&apos;s figures and the table agree</p>
}

export function MarketRate({ rate, brief }: { rate: NewestRate | null; brief: RateImportBrief }) {
  return (
    <fieldset className={styles.panel}>
      <legend>Risk-free rate</legend>
      <p>{rate ? rateText(rate) : 'no rate entered'}</p>
      <ImportLine brief={brief} />
      <Link to="/admin/rates">Open the repo rate</Link>
    </fieldset>
  )
}

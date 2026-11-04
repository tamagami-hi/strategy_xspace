import { useState } from 'react'
import { Tabs } from '../../components/Tabs'
import styles from '../../styles/admin.module.css'
import { CostTable } from './CostTable'
import { CHARGES, LOTS, PLANS, SESSIONS } from './costSpecs'
import { LotImport } from './LotImport'

const TABS = [
  ['lots', 'Lot sizes'],
  ['charges', 'Charges'],
  ['sessions', 'Sessions'],
  ['plans', 'Brokerage plans'],
] as const

type Tab = (typeof TABS)[number][0]

export function AdminCostsPage() {
  const [tab, setTab] = useState<Tab>('lots')
  return (
    <section className={styles.page} aria-label="Costs">
      <h2>Lot sizes, charges and brokerage</h2>
      <p className={styles.note}>
        A run that uses a row not verified says so in its results. Each row applies from its date; a second row for the same
        date is refused.
      </p>
      <Tabs label="Cost tables" tabs={TABS} chosen={tab} onChoose={setTab}>
        {tab === 'lots' && (
          <div className={styles.page}>
            <LotImport />
            <CostTable key={tab} spec={LOTS} />
          </div>
        )}
        {tab === 'charges' && <CostTable key={tab} spec={CHARGES} />}
        {tab === 'sessions' && <CostTable key={tab} spec={SESSIONS} />}
        {tab === 'plans' && <CostTable key={tab} spec={PLANS} />}
      </Tabs>
    </section>
  )
}

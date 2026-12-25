import type { ReactNode } from 'react'
import styles from '../../styles/admin.module.css'
import { ChargesLook } from './ChargesLook'
import { ChargeTies } from './ChargeTies'
import { CostTable } from './CostTable'
import { CHARGES, FREEZES, LOTS, PLANS, SESSIONS } from './costSpecs'
import { LotImport } from './LotImport'
import { OneSided } from './OneSided'

function CostPage({ label, children }: { label: string; children: ReactNode }) {
  return (
    <section className={styles.page} aria-label={label}>
      <p className={styles.lead}>
        A run that uses a row not verified says so in its results. Each row applies from its date; a second row for the same
        date is refused.
      </p>
      {children}
    </section>
  )
}

export function AdminLotsPage() {
  return (
    <CostPage label="Lot sizes">
      <LotImport />
      <CostTable spec={LOTS} />
    </CostPage>
  )
}

export function AdminChargesPage() {
  return (
    <CostPage label="Charges">
      <ChargesLook />
      <CostTable spec={CHARGES} />
      <ChargeTies />
      <OneSided />
    </CostPage>
  )
}

export function AdminSessionsPage() {
  return (
    <CostPage label="Sessions">
      <CostTable spec={SESSIONS} />
    </CostPage>
  )
}

export function AdminPlansPage() {
  return (
    <CostPage label="Brokerage plans">
      <CostTable spec={PLANS} />
    </CostPage>
  )
}

export function AdminFreezesPage() {
  return (
    <CostPage label="Freeze quantities">
      <CostTable spec={FREEZES} />
    </CostPage>
  )
}

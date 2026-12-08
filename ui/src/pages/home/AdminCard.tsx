import { Link } from '@tanstack/react-router'
import { useAdminMarket, useServiceHealth, useUsage } from '../../api/queries/home'
import { Card } from '../../components/Card'
import { ReadFailure } from '../../components/ReadFailure'
import styles from '../../styles/home.module.css'
import { type Fact, Facts } from './Facts'
import { accountsText, budgetText, problemsOf, rateImportText, serviceText, storedText } from './facts'

export function AdminCard() {
  const usage = useUsage(true)
  const market = useAdminMarket(true)
  const health = useServiceHealth(true)
  const service = serviceText(health.data, health.isError)
  const facts: Fact[] = [
    ...(usage.data
      ? [
          { label: 'Accounts', value: accountsText(usage.data.items), to: '/admin/users' as const },
          { label: 'Results stored', value: storedText(usage.data.items), to: '/admin/usage' as const },
        ]
      : []),
    ...(market.data
      ? [
          { label: 'Replay store', value: budgetText(market.data.store), to: '/admin/storage' as const },
          {
            label: 'Repo rate',
            value: rateImportText(market.data.rate_import),
            to: '/admin/rates' as const,
            tone: market.data.rate_import.open > 0 ? ('problem' as const) : undefined,
          },
        ]
      : []),
    { label: 'Service', value: service, to: '/admin/health', tone: service === 'healthy' ? undefined : 'problem' },
  ]
  const problems = problemsOf(market.data)
  return (
    <Card title="Admin" actions={<Link to="/admin/health">Service health</Link>}>
      <ReadFailure what="The usage" query={usage} />
      <Facts label="Admin" facts={facts} />
      {problems.length > 0 && (
        <ul className={styles.problems} aria-label="Problems">
          {problems.map((problem) => (
            <li key={problem}>{problem}</li>
          ))}
        </ul>
      )}
    </Card>
  )
}

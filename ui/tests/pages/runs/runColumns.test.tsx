import { render } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { MetricCell } from '../../../src/pages/runs/runColumns'

const METRIC = { value: 90000, n: 1, unit: 'paise' }

function shown(basis: string, label?: string) {
  return render(<MetricCell metric={METRIC} basis={basis} label={label} />).container.textContent
}

describe('MetricCell', () => {
  it('says one of its basis in the singular', () => {
    expect(shown('days')).toBe('₹900.00 1 day')
    expect(shown('trades')).toBe('₹900.00 1 trade')
    expect(shown('days traded')).toBe('₹900.00 1 day traded')
    expect(shown('lots traded')).toBe('₹900.00 1 lot traded')
  })

  it('keeps its label and says many in the plural', () => {
    const many = render(<MetricCell metric={{ ...METRIC, n: 7 }} basis="days" label="excl. brokerage" />)
    expect(many.container.textContent).toBe('₹900.00 excl. brokerage, 7 days')
  })

  it('shows the value alone with no basis', () => {
    expect(shown('')).toBe('₹900.00')
  })
})

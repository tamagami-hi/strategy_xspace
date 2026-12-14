import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { ReplayPnl } from '../../src/api/types/replay'
import { PnlCard, Slippage, netSoFar } from '../../src/replay/PnlCard'

const PNL: ReplayPnl = {
  realised_paise: 123_456_78,
  unrealised_paise: -5_000,
  charges_paise: 6_203,
  slippage_paise: 1_500,
  slippage_pct_paise: 2_500,
}

function figure(name: string) {
  return screen.getByRole('group', { name })
}

function tone(name: string) {
  return figure(name).querySelector('strong')?.getAttribute('data-tone') ?? null
}

describe('netSoFar', () => {
  it('is what is realised and unrealised, less the charges and the percentage slippage', () => {
    expect(netSoFar(PNL)).toBe(123_456_78 - 5_000 - 6_203 - 2_500)
  })

  it('takes nothing for a percentage the version does not set, nor for the slippage measured in its fills', () => {
    expect(netSoFar({ ...PNL, slippage_pct_paise: null })).toBe(123_456_78 - 5_000 - 6_203)
    expect(netSoFar({ ...PNL, slippage_paise: 9_999_999 })).toBe(netSoFar(PNL))
  })

  it.each(['realised_paise', 'unrealised_paise', 'charges_paise'] as const)('is unknown when %s is', (part) => {
    expect(netSoFar({ ...PNL, [part]: null })).toBeNull()
  })

  it('is nothing before a state has come', () => {
    expect(netSoFar(null)).toBeUndefined()
  })
})

describe('PnlCard', () => {
  it('shows the net first, then realised, unrealised and charges, with their basis', () => {
    render(<PnlCard pnl={PNL} fills={3} plan={null} />)
    expect(figure('Net so far')).toHaveTextContent('₹1,23,319.75')
    expect(figure('Net so far')).toHaveTextContent('after charges and slippage %, excl. brokerage')
    expect(figure('Realised')).toHaveTextContent('₹1,23,456.78')
    expect(figure('Unrealised')).toHaveTextContent('-₹50.00')
    expect(figure('Charges')).toHaveTextContent('₹62.03')
    expect(figure('Charges')).toHaveTextContent('3 fills · excl. brokerage')
  })

  it('tones the net, the realised and the unrealised by their sign, and never the charges', () => {
    render(<PnlCard pnl={{ ...PNL, realised_paise: -100, unrealised_paise: 50 }} fills={3} plan={null} />)
    expect(tone('Net so far')).toBe('loss')
    expect(tone('Realised')).toBe('loss')
    expect(tone('Unrealised')).toBe('gain')
    expect(tone('Charges')).toBeNull()
  })

  it('says one fill in the singular', () => {
    render(<PnlCard pnl={PNL} fills={1} plan={null} />)
    expect(figure('Charges')).toHaveTextContent('1 fill · excl. brokerage')
  })

  it('names the brokerage plan when the replay has one, in the charges and not in the net', () => {
    render(<PnlCard pnl={PNL} fills={3} plan="the flat plan" />)
    expect(figure('Charges')).toHaveTextContent('3 fills · brokerage by the flat plan')
    expect(figure('Charges')).not.toHaveTextContent('excl. brokerage')
    expect(figure('Net so far')).not.toHaveTextContent('excl. brokerage')
  })

  it('says the brokerage is at least and the net at most while no freeze quantity is in force', () => {
    render(<PnlCard pnl={{ ...PNL, brokerage_at_least: true }} fills={3} plan="the flat plan" />)
    expect(figure('Charges')).toHaveTextContent('3 fills · brokerage at least, by the flat plan: no freeze quantity in force')
    expect(figure('Net so far')).toHaveTextContent('at most, after charges and slippage %')
  })

  it('names no slippage % in the net of a version that sets none', () => {
    render(<PnlCard pnl={{ ...PNL, slippage_pct_paise: null }} fills={3} plan={null} />)
    expect(figure('Net so far')).toHaveTextContent('after charges, excl. brokerage')
  })

  it('says what it was not given is unknown, with no tone and never a zero', () => {
    render(<PnlCard pnl={{ ...PNL, charges_paise: null }} fills={3} plan={null} />)
    expect(figure('Net so far')).toHaveTextContent('unknown')
    expect(tone('Net so far')).toBeNull()
    expect(figure('Charges')).toHaveTextContent('unknown')
    expect(figure('Realised')).toHaveTextContent('₹1,23,456.78')
  })

  it('shows no sum before a state has come', () => {
    const { container } = render(<PnlCard pnl={null} fills={0} plan={null} />)
    expect(container).not.toHaveTextContent('₹')
    expect(container).not.toHaveTextContent('unknown')
  })
})

describe('Slippage', () => {
  it("shows the version's slippage percentage as its own line, moving no other", () => {
    render(<Slippage pnl={PNL} />)
    expect(figure('Percentage slippage')).toHaveTextContent('₹25.00')
    expect(figure('Percentage slippage')).toHaveTextContent('moves no decision')
    expect(figure('Measured slippage')).toHaveTextContent('₹15.00')
  })

  it('shows an unset slippage percentage as unset, never 0', () => {
    render(<Slippage pnl={{ ...PNL, slippage_pct_paise: null }} />)
    expect(figure('Percentage slippage')).toHaveTextContent('unset')
  })

  it('shows a percentage of nothing yet as zero, since the version set one', () => {
    render(<Slippage pnl={{ ...PNL, slippage_pct_paise: 0 }} />)
    expect(figure('Percentage slippage')).toHaveTextContent('₹0.00')
  })

  it('says measured slippage it was not given is unknown, not unset', () => {
    render(<Slippage pnl={{ ...PNL, slippage_paise: null }} />)
    expect(figure('Measured slippage')).toHaveTextContent('unknown')
  })

  it('says a replay does not name its cost rows, and shows no sum before a state has come', () => {
    const { container } = render(<Slippage pnl={null} />)
    expect(screen.getByText('The replay does not say whether its cost rows are verified.')).toBeInTheDocument()
    expect(container).not.toHaveTextContent('₹')
  })
})

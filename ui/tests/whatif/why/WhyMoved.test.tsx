import { render, screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { Missing, WhatIfLineName, WhyMoved as Why } from '../../../src/api/types/whatif'
import { WhyMoved } from '../../../src/whatif/why/WhyMoved'
import { THREE } from '../timeAnswers'
import { WHY } from './whyPage'

function show(changed: Partial<Why> = {}, line: WhatIfLineName = 'normal', missing: Missing = {}) {
  render(<WhyMoved why={{ ...WHY, ...changed }} line={line} ts={THREE + 1_200_000} missing={missing} />)
}

function rows() {
  return screen.getAllByRole('listitem').map((each) => [within(each).getByRole('heading').textContent, each.querySelector('strong')?.textContent])
}

function sumAsShown() {
  const paise = rows().map(([, text]) => Math.round(Number((text ?? '').replace(/[₹,+]/g, '').replace('−', '-')) * 100))
  return paise.reduce((sum, each) => sum + each, 0)
}

describe('why the price moved', () => {
  it('names the five forces of a line, and as shown they add up to its price to the paisa', () => {
    show()
    expect(rows()).toEqual([
      ['The index', '−₹9.00'],
      ['Time', '−₹1.65'],
      ['Volatility', '+₹4.50'],
      ['The smile', '+₹1.05'],
      ['The futures gap', '+₹0.25'],
    ])
    expect(sumAsShown()).toBe(5975 - 6460)
    expect(screen.getByText('From ₹64.60 where the line begins to ₹59.75 at 15:20: −₹4.85.')).toBeVisible()
    expect(screen.getByText('The parts add up to it, and nothing is left over.')).toBeVisible()
  })

  it("names gamma inside the index's part and never beside it", () => {
    show()
    const [index, ...others] = screen.getAllByRole('listitem')
    expect(index).toHaveTextContent('Of it −₹10.20 is delta times the move and +₹1.20 is gamma, what the index did beyond that.')
    expect(index.querySelectorAll('[data-part="gamma"]')).toHaveLength(1)
    for (const each of others) {
      expect(each).not.toHaveTextContent(/gamma/i)
      expect(each.querySelector('[data-part="gamma"]')).toBeNull()
    }
  })

  it.each([[null], [undefined]])('says when the part of gamma is unknown (%s)', (beyond) => {
    show({ index_beyond_delta_paise: beyond })
    expect(screen.getAllByRole('listitem')[0]).toHaveTextContent('How much of it is gamma is unknown.')
    expect(document.querySelector('[data-part="gamma"]')).toBeNull()
  })

  it('gives the real day one bar more, not explained, and they add up with it', () => {
    show({ to_paise: 6075, left_over_paise: 100 }, 'real')
    expect(rows().at(-1)).toEqual(['Not explained', '+₹1.00'])
    expect(rows()).toHaveLength(6)
    expect(sumAsShown()).toBe(6075 - 6460)
    expect(screen.getByText('From ₹64.60 at the start to ₹60.75 at 15:20: −₹3.85.')).toBeVisible()
    expect(screen.getByText('The parts add up to it with what the rule does not explain.')).toBeVisible()
  })

  it.each([
    ['on a line with something left over', { to_paise: 6075, left_over_paise: 100 }, 'normal'],
    ['where they miss the price of a line', { time_paise: -160 }, 'normal'],
    ['where they miss the price of the real day', { time_paise: -160 }, 'real'],
  ] as const)('shows no parts that do not add up, %s', (_, changed, line) => {
    show(changed, line)
    expect(screen.queryAllByRole('listitem')).toEqual([])
    expect(screen.getByText('The parts read here do not add up to the price, so they are not shown.')).toBeVisible()
  })

  it('makes one bar of time and volatility where the real day cannot tell them apart', () => {
    show({ time_paise: 390, volatility_paise: null, smile_paise: null }, 'real', { 'why.volatility': 'one_with_time', 'why.smile': 'one_with_time' })
    expect(rows()).toEqual([
      ['The index', '−₹9.00'],
      ['Time and volatility', '+₹3.90'],
      ['The futures gap', '+₹0.25'],
      ['Not explained', '₹0.00'],
    ])
    expect(screen.getByText('Late on an expiry day the real prices do not tell the two apart.')).toBeVisible()
  })

  it('says of an unknown force that it is unknown and why, and claims no sum', () => {
    show({ volatility_paise: null }, 'normal', { 'why.volatility': 'no_smile' })
    expect(rows()[2]).toEqual(['Volatility', 'unknown'])
    expect(screen.getAllByRole('listitem')[2]).toHaveTextContent('Not known: no option around the index traded at this minute.')
    expect(screen.queryByText(/add up/)).not.toBeInTheDocument()
  })

  it('draws a loss to the left of the middle and a gain to the right, the largest over its whole half', () => {
    show()
    const bars = screen.getAllByRole('listitem').map((each) => each.querySelector<HTMLElement>('[data-part="force"]')?.style)
    expect(bars.map((style) => [style?.left, style?.width])).toEqual([
      ['0%', '50%'],
      ['40.8%', '9.2%'],
      ['50%', '25%'],
      ['50%', '5.8%'],
      ['50%', '1.4%'],
    ])
  })
})

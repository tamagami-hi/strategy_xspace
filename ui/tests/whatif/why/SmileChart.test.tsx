import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import type { ReadingAnswer, SmilePoint } from '../../../src/api/types/whatif'
import { SmileChart } from '../../../src/whatif/why/SmileChart'
import { READING } from '../answers'
import { THREE } from '../timeAnswers'

const SETTLING = 'Not shown: in the last half hour part of the settlement is known, and a volatility read from what is left is far too high.'
const { smile } = READING

function show(changed: Partial<ReadingAnswer> = {}, mark: string | null = 'Not tested yet') {
  render(<SmileChart reading={{ ...READING, missing: {}, ts: THREE + 1_200_000, ...changed }} atm={2_000_000} mark={mark} />)
}

function drawn(name: string) {
  return [...document.querySelectorAll(`[data-smile="${name}"] polyline`)].map((each) => each.getAttribute('points'))
}

describe('the smile', () => {
  it('draws the start and the minute one over the other, each with its own dash and its name', () => {
    show()
    expect(drawn('start')).toEqual(['0,11.8 25,58.8 50,88.2 75,100 100,94.1'])
    expect(drawn('there')).toEqual(['0,0 25,52.9 50,88.2 75,100 100,88.2'])
    const dash = (name: string) => document.querySelector(`[data-smile="${name}"]`)?.getAttribute('data-dash')
    expect(dash('start')).not.toBe(dash('there'))
    expect(screen.getByText('At the start')).toBeVisible()
    expect(screen.getByText('At 15:20, normal line')).toBeVisible()
    expect(screen.getByText('14.3%')).toBeVisible()
    expect(screen.getByText('12.6%')).toBeVisible()
    expect(screen.getByText('19,800')).toBeVisible()
    expect(screen.getByText('20,200')).toBeVisible()
    expect(screen.getByText('At 20,000: 12.8% at the start, 12.8% at 15:20.')).toBeVisible()
  })

  it('carries "Not tested yet" in the picture itself, as long as it is given', () => {
    show()
    expect(screen.getByRole('figure')).toHaveTextContent('Not tested yet')
  })

  it('leaves a gap at a strike without a volatility', () => {
    const there: SmilePoint[] = (smile?.there ?? []).map((each, at) => (at === 2 ? { ...each, iv: null } : each))
    show({ smile: { start: smile?.start ?? null, there } })
    expect(drawn('there')).toEqual(['0,0 25,52.9', '75,100 100,88.2'])
    expect(screen.getByText('At 20,000: 12.8% at the start, unknown at 15:20.')).toBeVisible()
  })

  it('draws the one that is there and says that the other is not', () => {
    show({ smile: { start: smile?.start ?? null, there: null }, missing: { 'smile.there': 'no_smile' } }, null)
    expect(drawn('start')).toHaveLength(1)
    expect(drawn('there')).toEqual([])
    expect(screen.getByText('The smile at 15:20 is not known: no option around the index traded at this minute.')).toBeVisible()
    expect(screen.getByRole('figure')).not.toHaveTextContent('Not tested yet')
  })

  it('is not shown in the last half hour of an expiry day, with the reason', () => {
    show({ smile: null, missing: { smile: 'part_of_the_settlement_is_known' } })
    expect(screen.getByText(SETTLING)).toBeVisible()
    expect(screen.queryByRole('figure')).not.toBeInTheDocument()
  })

  it('says where to find it when the answer is for the straddle and carries none', () => {
    show({ smile: undefined })
    expect(screen.getByText('The smile is read with one option: choose a call or a put above.')).toBeVisible()
  })
})

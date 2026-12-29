import { act, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import type { WhatIfOffer } from '../../../src/api/types/whatif'
import { OFFER, SETTING } from '../answers'
import { SESSION, NO_LINE, columns, linesTab } from './page'

const PUSHED = 'Hardly any drawn path gets there. This one is pushed.'
const ONE_PAST_DAY = "Each line is one past day, brought to today's size, so two days can show the same line."
const LATER = { day: '2025-04-07', words: 'made up, a later day' }
const NAMED: WhatIfOffer = { ...OFFER, named_days: [...OFFER.named_days, LATER] }

function choose(name: string, option: string) {
  return userEvent.selectOptions(screen.getByRole('combobox', { name }), option)
}

function press(name: string) {
  return userEvent.click(screen.getByRole('button', { name }))
}

function saidOf(line: string) {
  return screen.getByText(line, { selector: 'dt' }).nextElementSibling?.textContent
}

describe('what each line is', () => {
  it('says the three lines in words, and the added one where there is one', () => {
    const { put } = linesTab({ setting: NO_LINE })
    expect(saidOf('Lower extreme')).toBe('the path nearest the lower edge')
    expect(saidOf('Normal')).toBe('the path nearest the middle')
    expect(saidOf('Upper extreme')).toBe('the path nearest the upper edge')
    expect(screen.queryByText('Added', { selector: 'dt' })).toBeNull()
    act(() => put({ setting: SETTING }))
    expect(saidOf('Added')).toContain('reaches 20,050 by 15:20')
  })

  it('says right under the three lines why two days can show the same one', () => {
    linesTab({ setting: NO_LINE })
    expect(screen.getByText('Upper extreme', { selector: 'dt' }).closest('dl')?.nextElementSibling).toHaveTextContent(ONE_PAST_DAY)
  })
})

describe('one more line, and never two', () => {
  it('asks for the line with the seed kept', async () => {
    const { onAsk } = linesTab({ setting: NO_LINE })
    await choose('One more line', 'target')
    await userEvent.type(screen.getByRole('spinbutton', { name: 'Reaches' }), '20050')
    const by = screen.getByLabelText('By')
    expect(by).toHaveValue('15:30')
    await userEvent.clear(by)
    await userEvent.type(by, '15:20')
    await press('Add the line')
    expect(onAsk.mock.calls).toEqual([[{ seed: 417, line: { kind: 'target', level_paise: 2_005_000, at_ts: 1678873800000 } }]])
  })

  it('puts another line in the place of the one there, and shows one column for it', async () => {
    const { onAsk } = linesTab()
    expect(screen.queryByRole('button', { name: 'Add the line' })).toBeNull()
    await choose('One more line', 'move')
    await choose('How far', '5')
    await press('Replace the added line')
    expect(onAsk.mock.calls).toEqual([[{ seed: 417, line: { kind: 'move', percent: 5 } }]])
    expect(columns().filter((each) => each === 'Added')).toHaveLength(1)
  })

  it('takes the added line away and keeps the seed', async () => {
    const { onAsk } = linesTab()
    await press('Take it away')
    expect(onAsk.mock.calls).toEqual([[{ seed: 417, line: null }]])
  })

  it('says what is missing and asks for nothing until it is there', async () => {
    const { onAsk } = linesTab({ setting: NO_LINE })
    await choose('One more line', 'target')
    await press('Add the line')
    const level = screen.getByRole('spinbutton', { name: 'Reaches' })
    expect(screen.getByRole('alert')).toHaveTextContent('Give the level the index is to reach.')
    expect(level).toBeInvalid()
    expect(onAsk).not.toHaveBeenCalled()
    await userEvent.type(level, '20050')
    expect(screen.queryByRole('alert')).toBeNull()
  })

  it('takes a target by points and says the level it comes to', async () => {
    const { onAsk } = linesTab({ setting: NO_LINE })
    await choose('One more line', 'target')
    await choose('Goes to', 'below')
    await userEvent.type(screen.getByRole('spinbutton', { name: 'Points' }), '80')
    expect(screen.getByText('That is 19,924.55.')).toBeVisible()
    await press('Add the line')
    const line = { kind: 'target', level_paise: 1_992_455, at_ts: SETTING.closes_ts }
    expect(onAsk.mock.calls).toEqual([[{ seed: SETTING.seed, line }]])
    await choose('Goes to', 'above')
    expect(screen.getByText('That is 20,084.55.')).toBeVisible()
    await choose('Goes to', 'level')
    expect(screen.getByRole('spinbutton', { name: 'Reaches' })).toHaveValue(null)
    expect(screen.queryByText(/^That is/)).toBeNull()
  })

  it('lets a minute that the picture has passed no longer be chosen', async () => {
    const { onAsk, put } = linesTab({ setting: NO_LINE })
    act(() => put({ setting: { ...NO_LINE, minute_ts: SETTING.minute_ts + 25 * 60_000 }, picture: null }))
    await choose('One more line', 'target')
    await userEvent.type(screen.getByRole('spinbutton', { name: 'Reaches' }), '20050')
    await userEvent.clear(screen.getByLabelText('By'))
    await userEvent.type(screen.getByLabelText('By'), '15:20')
    await press('Add the line')
    expect(screen.getByRole('alert')).toHaveTextContent('Choose a minute from 15:26 to 15:30.')
    expect(onAsk).not.toHaveBeenCalled()
  })

  it('keeps a half-filled line while the tab is closed', async () => {
    const { view } = linesTab({ setting: NO_LINE })
    await choose('One more line', 'target')
    await userEvent.type(screen.getByRole('spinbutton', { name: 'Reaches' }), '20050')
    view.unmount()
    linesTab({ setting: NO_LINE })
    expect(screen.getByRole('spinbutton', { name: 'Reaches' })).toHaveValue(20050)
  })
})

describe('a named extreme day', () => {
  it('is offered from before the start alone, and each other one says why it is not', async () => {
    const { onAsk } = linesTab({ setting: NO_LINE, offer: NAMED })
    await choose('One more line', 'day')
    const days = screen.getByRole('combobox', { name: 'Which day' })
    expect(within(days).getAllByRole('option').map((each) => each.textContent)).toEqual(['Choose a day', '23 March 2020, the market halted'])
    expect(within(screen.getByRole('list', { name: 'Not offered' })).getAllByRole('listitem').map((each) => each.textContent)).toEqual([
      '4 June 2024, election count: it came after this day, so nothing of it was known yet',
      '7 April 2025, made up, a later day: it came after this day, so nothing of it was known yet',
    ])
    await choose('Which day', '2020-03-23')
    await userEvent.click(screen.getByRole('checkbox', { name: 'Its opening gap first' }))
    await press('Add the line')
    expect(onAsk.mock.calls).toEqual([[{ seed: 417, line: { kind: 'day', date: '2020-03-23', sized: true, gap: true } }]])
  })

  it('says why no day can be chosen where none lies before the start', async () => {
    linesTab({ setting: { ...NO_LINE, day: '2020-01-10' }, offer: NAMED })
    await choose('One more line', 'day')
    expect(screen.queryByRole('combobox', { name: 'Which day' })).toBeNull()
    expect(screen.getByText('No named day lies before this one.')).toBeInTheDocument()
  })

  it('is one real day, not a likelihood', () => {
    const { put } = linesTab()
    expect(screen.queryByText('One real day, not a likelihood.')).toBeNull()
    act(() => put({ setting: { ...SETTING, line: { kind: 'day', date: '2020-03-23', sized: true, gap: false } } }))
    expect(saidOf('Added')).toContain('as on 23 March 2020 (the market halted), sized to today by India VIX')
    expect(screen.getByText('One real day, not a likelihood.')).toBeInTheDocument()
  })
})

describe('a pushed line', () => {
  it('says so by the warning of the answer, with no count before the paths have passed', () => {
    const { put } = linesTab()
    expect(screen.queryByText(PUSHED)).toBeNull()
    expect(screen.queryByText(/212/)).toBeNull()
    act(() => put({ setting: { ...SETTING, line_reached_by_paths: 12, warnings: ['line_is_pushed'] } }))
    expect(screen.getByText(PUSHED)).toBeInTheDocument()
    expect(screen.queryByText(/\b12 of\b/)).toBeNull()
  })

  it('gives the count once the paths have passed', () => {
    linesTab({
      offer: { ...OFFER, marks: { ...OFFER.marks, paths: true } },
      setting: { ...SETTING, line_reached_by_paths: 12, warnings: ['line_is_pushed'] },
    })
    expect(screen.getByText('12 of 2,000 paths come as near on their own.')).toBeInTheDocument()
  })
})

describe('drawing again', () => {
  it('takes a new seed and keeps the added line', async () => {
    vi.stubGlobal('crypto', { getRandomValues: (into: Uint32Array) => into.fill(90_210) })
    const { onAsk } = linesTab()
    expect(screen.queryByText(/seed/i)).not.toBeInTheDocument()
    await press('Draw again')
    expect(onAsk.mock.calls).toEqual([[{ seed: 90_210, line: SETTING.line }]])
  })

  it('asks for nothing while an answer is awaited', async () => {
    const { onAsk } = linesTab({ asking: true })
    for (const name of ['Draw again', 'Take it away', 'Replace the added line']) {
      expect(screen.getByRole('button', { name })).toHaveAttribute('aria-disabled', 'true')
      await press(name)
    }
    expect(onAsk).not.toHaveBeenCalled()
  })
})

describe('on a running day', () => {
  it('nothing is drawn again by hand, a line may be added, and the rest of today is not offered as known', () => {
    linesTab({ session: { ...SESSION, live: { snapshot: false, what_if: null } } })
    expect(screen.queryByRole('button', { name: 'Draw again' })).not.toBeInTheDocument()
    expect(screen.getByText('Live: the paths are drawn anew once a minute, by themselves.')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Replace the added line' })).toBeInTheDocument()
    expect(screen.getByText('The rest of today has not happened yet.')).toBeInTheDocument()
  })

  it('that has ended nothing new is asked for', async () => {
    const { onAsk } = linesTab({ session: { ...SESSION, live: { snapshot: true, what_if: null } } })
    expect(screen.getByText('The market has closed: nothing new is drawn on this picture.')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /Draw again|added line/ })).not.toBeInTheDocument()
    await press('Take it away')
    expect(onAsk).not.toHaveBeenCalled()
  })
})

describe('a refused line', () => {
  it('is said beside the form for the two reasons that are about the line, and for no other', () => {
    const { put } = linesTab({ refused: 'line_out_of_reach' })
    expect(screen.getByRole('alert')).toHaveTextContent('No path can be made to go there, so the line was not added.')
    act(() => put({ refused: 'day_after_the_start' }))
    expect(screen.getByRole('alert')).toHaveTextContent('That day came after this one, so the line was not added.')
    act(() => put({ refused: 'locked' }))
    expect(screen.queryByRole('alert')).toBeNull()
  })
})

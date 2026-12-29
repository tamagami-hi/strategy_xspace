import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { PARTS } from '../../../src/pages/whatif/parts'
import { pointer } from '../../../src/whatif/pointer'
import { PICTURE } from '../answers'
import { MINUTE, PROVEN, THREE } from '../timeAnswers'
import { PUT, openWhy } from './whyPage'

const STRADDLE = 'atm_straddle'
const lines = (asked: readonly { line: string }[]) => asked.map(({ line }) => line).toSorted()

describe('the tab Why', () => {
  it('stands after Chain and before Time', () => {
    expect(PARTS.slice(1, 4).map(({ title }) => title)).toEqual(['Chain', 'Why', 'Time'])
  })

  it('shows its four parts one below the other, read for the straddle on the normal line', async () => {
    openWhy()
    await screen.findByRole('region', { name: 'Why the price moved' })
    expect(screen.getAllByRole('region').map((each) => each.getAttribute('aria-label'))).toEqual([
      'Why the price moved',
      'Priced in against what came',
      'The smile',
      'If the index and volatility move',
    ])
    expect(screen.getByRole('combobox', { name: 'For' })).toHaveValue(STRADDLE)
    expect(screen.getByRole('radio', { name: 'Normal' })).toBeChecked()
  })

  it('names the strike the reading was priced for, never the one the setting stood at', async () => {
    openWhy({ normal: { strike_paise: 2_010_000 } })
    expect(screen.queryByText(/^held at/)).toBeNull()
    expect(await screen.findByText('held at 20,100')).toBeVisible()
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'For' }), PUT)
    expect(screen.queryByText(/^held at/)).toBeNull()
  })

  it('asks what came once a line, and once more for a minute pointed at', async () => {
    const { asked } = openWhy()
    await waitFor(() => expect(lines(asked)).toEqual(['added', 'lower', 'normal', 'real', 'upper']))
    act(() => pointer.put(THREE + 5 * MINUTE))
    await waitFor(() => expect(asked).toHaveLength(6))
    await act(() => new Promise((resolve) => setTimeout(resolve, 400)))
    expect(asked).toHaveLength(6)
    expect(asked.at(-1)).toEqual({ line: 'normal', ts: THREE + 5 * MINUTE, contract: STRADDLE, version: PICTURE.version })
  })

  it('asks for nothing before there is a picture', async () => {
    const { asked, show } = openWhy({}, { picture: null })
    expect(screen.getByText('Why a price moved is read with the first picture.')).toBeVisible()
    expect(asked).toEqual([])
    show({})
    await waitFor(() => expect(asked).toHaveLength(5))
  })

  it("asks for nothing out of the column's view", async () => {
    const { asked, seen } = openWhy({}, {}, () => false)
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)))
    expect(asked).toEqual([])
    seen.show(() => true)
    await waitFor(() => expect(asked).toHaveLength(5))
  })

  it("says nothing of prices that are not judged, and that they failed their test where they have", async () => {
    const { show } = openWhy()
    await screen.findByRole('region', { name: 'The smile' })
    expect(screen.queryByText(/not tested yet/i)).not.toBeInTheDocument()
    show({ offer: { ...PROVEN, marks: { ...PROVEN.marks, prices: false } } })
    expect(screen.getByText("The rule's prices have not passed their test.")).toBeVisible()
    expect(screen.getByText('Test not passed')).toBeVisible()
  })

  it('says why a part is not there', async () => {
    openWhy({ normal: { why: null, table: null, smile: null, missing: { why: 'no_smile', table: 'halted', smile: 'not_built_yet' } } })
    expect(await screen.findByText('Why the price moved is not known: no option around the index traded at this minute.')).toBeVisible()
    expect(screen.getByText('These prices are not known: trading is halted there.')).toBeVisible()
    expect(screen.getByText('The smile is not known: not built yet.')).toBeVisible()
  })

  it.each([
    ['the price at both ends', { range: { by_the_rule_s_range_paise: [6210, 6725] as const } }, "With the rule's numbers at either end of their range this price would be ₹62.10 or ₹67.25."],
    ['why there is none', { range: null, missing: { range: 'no_range' as const } }, "What this price would be at either end of the rule's range is not known: a number of the rule has no range."],
  ])('says how far the rule itself is sure: %s', async (_, normal, words) => {
    openWhy({ normal })
    expect(await screen.findByText(words)).toBeVisible()
  })

  it('names no range for a price that traded', async () => {
    openWhy({ normal: { range: null, missing: { range: 'it_traded' } } })
    await screen.findByRole('region', { name: 'Why the price moved' })
    expect(document.body.textContent).not.toMatch(/range/)
  })

  it('foretells nothing, on any part', async () => {
    openWhy({}, { offer: PROVEN })
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'For' }), PUT)
    await within(await screen.findByRole('region', { name: 'Why the price moved' })).findAllByRole('listitem')
    expect(document.body.textContent).not.toMatch(/likel|chance|probab|will /i)
  })
})

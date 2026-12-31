import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { Explained } from '../../../src/api/types/whatifEvents'
import { BUDGET, FEW, LAST_HOUR, RBI } from '../../whatif/events/cases'
import { LINK, START, THE_OFFER, begun, pictureOf, settle, startAndDraw, stateAt, visit } from './desk'

vi.mock('../../../src/whatif/WhatIfChart', () => import('../../whatif/StandInChart'))

const MINUTE = 60_000
const SPEECH = START + 15 * MINUTE
const POLICY: Explained = { ...RBI, at_ts: SPEECH, days: [{ ...RBI.days[0], day: '2021-01-29' }] }
const FEW_BUTTON = /^Few days: this rests on 93 past days\.$/

const scrolled = vi.fn(function (this: Element) {
  return this.getAttribute('aria-label')
})

beforeEach(() => {
  localStorage.clear()
  scrolled.mockClear()
  Element.prototype.scrollIntoView = scrolled as never
})

async function open(explained: readonly Explained[]) {
  const started = await startAndDraw()
  started.pictures.reply = (keys) => Response.json({ ...pictureOf(keys, 2, 1), explained })
  await started.say(stateAt(1, { version: 2 }))
  return started
}

function standing() {
  return within(screen.getByRole('group', { name: 'Where it stands' }))
}

function revealed() {
  return scrolled.mock.results.map(({ value }) => value as string)
}

describe('a warning in the row above the charts', () => {
  it('is a button that opens the tab at its block, from any tab', async () => {
    await open([{ ...BUDGET, at_ts: SPEECH }, FEW, LAST_HOUR])
    await userEvent.click(screen.getByRole('tab', { name: 'Lines' }))
    await userEvent.click(standing().getByRole('button', { name: FEW_BUTTON }))
    expect(screen.getByRole('tab', { name: 'Basis' })).toHaveAttribute('aria-selected', 'true')
    expect(screen.getByRole('region', { name: 'Few days' })).toHaveFocus()
    expect(revealed()).toEqual(['Few days'])
  })

  it('goes to its block again when the tab is open already, and to none when the tab is opened by hand', async () => {
    await open([{ ...BUDGET, at_ts: SPEECH }, FEW, LAST_HOUR])
    await userEvent.click(screen.getByRole('tab', { name: 'Basis' }))
    expect(revealed()).toEqual([])
    await userEvent.click(standing().getByRole('button', { name: FEW_BUTTON }))
    await userEvent.click(standing().getByRole('button', { name: /^The last hour of an expiry day/ }))
    expect(revealed()).toEqual(['Few days', 'The last hour of an expiry day'])
    await userEvent.click(screen.getByRole('tab', { name: 'Lines' }))
    await userEvent.click(screen.getByRole('tab', { name: 'Basis' }))
    expect(revealed()).toHaveLength(2)
  })

  it('goes to its block once: not again when the picture was away for a minute and is back', async () => {
    const { say, pictures } = await open([FEW])
    await userEvent.click(standing().getByRole('button', { name: FEW_BUTTON }))
    await say(stateAt(2, { version: 2, refused: { reason: 'no_smile', ts: START + 2 * MINUTE } }))
    expect(screen.queryByRole('region', { name: 'Few days' })).not.toBeInTheDocument()
    pictures.reply = (keys) => Response.json({ ...pictureOf(keys, 3, 3), explained: [FEW] })
    await say(stateAt(3, { version: 3 }))
    expect(screen.getByRole('region', { name: 'Few days' })).toBeVisible()
    expect(revealed()).toEqual(['Few days'])
  })

  it('stands beside the word on the test, once and on no chart, and goes with its reason', async () => {
    const { pictures, say } = await open([FEW])
    expect(standing().getByRole('button', { name: FEW_BUTTON })).toBeVisible()
    expect(screen.getByText('Tried on open days, not yet on unseen ones').nextElementSibling).toBe(standing().getByRole('button', { name: FEW_BUTTON }))
    expect(screen.getAllByRole('button', { name: FEW_BUTTON })).toHaveLength(1)
    pictures.reply = (keys) => Response.json({ ...pictureOf(keys, 3, 2), explained: [] })
    await say(stateAt(2, { version: 3 }))
    expect(screen.queryByRole('button', { name: FEW_BUTTON })).not.toBeInTheDocument()
  })
})

describe('the line on the band of the straddle', () => {
  const LINE = /^Careful: the straddle left its band on 7 of the last 20 days$/
  const WHOLE = /^Careful: on 7 of the last 20 days with 0 or 1 day left, the straddle stood outside its band an hour later\./

  async function counted(day: string) {
    const after_each_day = [{ day, counted: 20, inside: 13, warns: true }]
    const watch = { ...THE_OFFER.watch, straddle_band: { last_days: 20, after_each_day } }
    const started = await begun(visit(LINK, {}, { ...THE_OFFER, watch }))
    await started.say(stateAt(0))
  }

  it('stands above the charts and opens Basis, where the whole of it stands first', async () => {
    await counted('2021-01-29')
    const line = standing().getByRole('button', { name: LINE })
    expect(line).toHaveAttribute('title', expect.stringMatching(WHOLE))
    expect(screen.getByText('Tried on open days, not yet on unseen ones').nextElementSibling).toBe(line)
    await userEvent.click(line)
    expect(screen.getByRole('tab', { name: 'Basis' })).toHaveAttribute('aria-selected', 'true')
    const whole = screen.getByText(WHOLE)
    expect(whole.parentElement?.firstElementChild).toBe(whole)
  })

  it('is not there on the day itself that was counted', async () => {
    await counted('2021-02-01')
    expect(standing().queryByRole('button', { name: LINE })).not.toBeInTheDocument()
  })
})

describe('the notice of an announcement on the page', () => {
  it('stands in a line of its own above the charts when the clock passes the minute, asks for nothing and opens the block', async () => {
    const { say, sent, pictures, strays } = await open([POLICY])
    await say(stateAt(14, { version: 2, minute_ts: START + MINUTE }))
    expect(screen.queryByText(/the RBI announces its decision now/)).not.toBeInTheDocument()
    const before = [sent.length, pictures.asked.length]
    await say(stateAt(15, { version: 2, minute_ts: START + MINUTE }))
    const notice = screen.getByText(/^10:00: the RBI announces its decision now\./)
    expect(notice).toHaveAttribute('title', notice.textContent)
    expect(notice.parentElement?.previousElementSibling).toBe(screen.getByRole('group', { name: 'Where it stands' }))
    expect(notice.parentElement?.nextElementSibling).toContainElement(screen.getAllByRole('region', { name: /^Chart 1 of/ })[0])
    expect([sent.length, pictures.asked.length]).toEqual(before)
    await userEvent.click(screen.getByRole('button', { name: 'What stands behind it' }))
    expect(screen.getByRole('region', { name: 'RBI day' })).toHaveFocus()
    expect([pictures.asked.length, strays]).toEqual([before[1], []])
  })
})

describe('an earlier day in a block', () => {
  it('opens What if there at the minute of the picture', async () => {
    const { router } = await open([POLICY])
    await userEvent.click(screen.getByRole('tab', { name: 'Basis' }))
    const link = within(screen.getByRole('region', { name: 'RBI day' })).getByRole('link', { name: '29 Jan 2021' })
    expect(THE_OFFER.days.minutes).toContain('2021-01-29')
    await userEvent.click(link)
    await settle()
    await waitFor(() => expect(router.state.location.search).toMatchObject({ underlying: 'NIFTY', date: '2021-01-29', minute: '09:46' }))
  })
})

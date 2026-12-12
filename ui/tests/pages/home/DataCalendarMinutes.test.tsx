import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it } from 'vitest'
import { type Route, held, json } from '../admin/serve'
import { DAYS, NIFTY_DAYS, NIFTY_MINUTES, calendar, minuteDays, step, switchable, withDays } from './calendarFixtures'

const SECONDS_GLYPH = 's'
const MINUTES_GLYPH = 'm'

function glyphs(cell: HTMLElement) {
  return [SECONDS_GLYPH, MINUTES_GLYPH].filter((glyph) => within(cell).queryByText(glyph) !== null)
}

const MINUTES = minuteDays([
  { date: '2026-10-20', spot: true, chain: true },
  { date: '2026-11-03', spot: true, chain: true },
  { date: '2026-11-04', spot: true, chain: true },
])

describe('the data calendar shows minutes beside seconds (UI-16)', () => {
  beforeEach(() => localStorage.clear())

  it('marks a day held only as minutes with the minutes symbol, a day held as both with both, and says so in words', async () => {
    withDays({ [NIFTY_MINUTES]: json(MINUTES) })
    const box = await calendar()
    const november = within(box).getByRole('table', { name: 'November 2026' })
    const alone = within(november).getByRole('link', { name: '2026-11-04: data, minutes. Replay NIFTY on this day' })
    expect(alone).toHaveTextContent('4')
    expect(glyphs(alone)).toEqual([MINUTES_GLYPH])
    expect(within(alone).getByText(MINUTES_GLYPH)).toHaveAttribute('aria-hidden', 'true')
    const both = within(november).getByRole('link', {
      name: '2026-11-03: data, seconds and minutes, in the replay store, expiry. Replay NIFTY on this day',
    })
    expect(glyphs(both)).toEqual([SECONDS_GLYPH, MINUTES_GLYPH])
    const seconds = within(november).getByRole('link', { name: '2026-11-02: data, seconds. Replay NIFTY on this day' })
    expect(glyphs(seconds)).toEqual([SECONDS_GLYPH])
    const beyond = within(november).getByRole('cell', { name: '2026-11-05: outside the archive' })
    expect(glyphs(beyond)).toEqual([])
    await step(box, 'Previous month')
    const october = within(box).getByRole('table', { name: 'October 2026' })
    const untrusted = within(october).getByRole('link', {
      name: '2026-10-20: axis untrusted, seconds and minutes, expiry. Replay NIFTY on this day',
    })
    expect(glyphs(untrusted)).toEqual([SECONDS_GLYPH, MINUTES_GLYPH])
  })

  it('names both symbols in the key, each drawn as it is on a day', async () => {
    withDays({ [NIFTY_MINUTES]: json(MINUTES) })
    const box = await calendar()
    const items = within(within(box).getByRole('list', { name: 'Legend' })).getAllByRole('listitem')
    const named = (name: string) => items.find((item) => item.querySelector('strong')?.textContent === name)
    const seconds = named('Seconds')
    const minutes = named('Minutes')
    expect(seconds?.lastElementChild).toHaveTextContent("Seconds: the archive holds the day's per-second file")
    expect(minutes?.lastElementChild).toHaveTextContent("Minutes: FYERS's stored 1-minute candles hold the day")
    expect(seconds?.firstElementChild).toHaveAttribute('aria-hidden', 'true')
    expect(seconds?.firstElementChild).toHaveTextContent(SECONDS_GLYPH)
    expect(minutes?.firstElementChild).toHaveAttribute('aria-hidden', 'true')
    expect(minutes?.firstElementChild).toHaveTextContent(MINUTES_GLYPH)
  })

  it('keeps still while the minutes load: no month until both reads answer, then the newest month of either', async () => {
    const minutes = held()
    const { sent } = withDays({ [NIFTY_MINUTES]: minutes.route as unknown as Route })
    const box = await screen.findByRole('region', { name: 'Data calendar' })
    const legend = within(box).getByRole('list', { name: 'Legend' })
    await waitFor(() => expect(sent.some((each) => each.path === '/api/v1/market/days?source=index:NIFTY')).toBe(true))
    await waitFor(() => expect(sent.some((each) => each.path === '/api/v1/market/candle-days?source=index:NIFTY')).toBe(true))
    expect(within(box).getByText("Reading NIFTY's days…")).toBeInTheDocument()
    expect(within(box).queryByRole('table')).not.toBeInTheDocument()
    minutes.answer(minuteDays([{ date: '2026-12-01', spot: true, chain: true }]))
    expect(await within(box).findByRole('table', { name: 'December 2026' })).toBeInTheDocument()
    expect(within(box).getByRole('list', { name: 'Legend' })).toBe(legend)
    expect(within(box).queryByText("Reading NIFTY's days…")).not.toBeInTheDocument()
  })

  it('keeps still while the seconds load after the minutes have answered', async () => {
    const seconds = held()
    withDays({ [NIFTY_DAYS]: seconds.route as unknown as Route, [NIFTY_MINUTES]: json(MINUTES) })
    const box = await screen.findByRole('region', { name: 'Data calendar' })
    expect(await within(box).findByText("Reading NIFTY's days…")).toBeInTheDocument()
    await new Promise((resolve) => setTimeout(resolve, 20))
    expect(within(box).queryByRole('table')).not.toBeInTheDocument()
    seconds.answer({ days: DAYS })
    expect(await within(box).findByRole('table', { name: 'November 2026' })).toBeInTheDocument()
  })

  it('names a failed read of the minutes beside the month the seconds draw, and reads them again when asked', async () => {
    const minutes = switchable(json(MINUTES))
    minutes.fail(true)
    withDays({ [NIFTY_MINUTES]: minutes.route })
    const box = await calendar()
    expect(await within(box).findByRole('alert')).toHaveTextContent("NIFTY's minute candles could not be read: the server failed")
    expect(
      within(box).getByRole('link', { name: '2026-11-03: data, seconds, in the replay store, expiry. Replay NIFTY on this day' }),
    ).toBeInTheDocument()
    minutes.fail(false)
    await userEvent.click(within(box).getByRole('button', { name: 'Read the minutes again' }))
    expect(await within(box).findByRole('link', { name: '2026-11-04: data, minutes. Replay NIFTY on this day' })).toBeInTheDocument()
    expect(within(box).queryByRole('alert')).not.toBeInTheDocument()
  })

  it('reads as seconds alone, with no alert, when the server holds no candle data', async () => {
    withDays({ [NIFTY_MINUTES]: json({ error: { code: 'unconfigured', message: 'no candle data' } }, 503) })
    const box = await calendar()
    expect(within(box).queryByRole('alert')).not.toBeInTheDocument()
    expect(within(box).getByRole('link', { name: '2026-11-02: data, seconds. Replay NIFTY on this day' })).toBeInTheDocument()
  })

  it('says which candle folders could not be read, since their days are missing', async () => {
    withDays({ [NIFTY_MINUTES]: json(minuteDays([], { unreadable: ['1MIN/CHAIN/NSE/NIFTY/2026'] })) })
    const box = await calendar()
    expect(
      within(box).getByText('These candle folders could not be read, so their days are missing: 1MIN/CHAIN/NSE/NIFTY/2026.'),
    ).toBeInTheDocument()
  })
})

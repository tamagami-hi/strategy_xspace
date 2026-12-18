import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it } from 'vitest'
import { json } from '../admin/serve'
import { BANKNIFTY_DAYS, CHAINS, DAYS, NIFTY_DAYS, NO_FILE, calendar, day, step, switchable, withDays } from './calendarFixtures'
import { CATALOGUE_PATH, renderHome } from './homeFixtures'

describe('the data calendar on the home', () => {
  beforeEach(() => localStorage.clear())

  it("opens on the newest archived day's month, and steps back to the first month and forward to the newest, no further", async () => {
    const { sent } = withDays()
    const box = await calendar()
    expect(within(box).getByRole('table', { name: 'November 2026' })).toBeInTheDocument()
    expect(within(box).getByRole('button', { name: 'Next month' })).toBeDisabled()
    await step(box, 'Previous month')
    expect(within(box).getByRole('table', { name: 'October 2026' })).toBeInTheDocument()
    await step(box, 'Previous month')
    expect(within(box).getByRole('table', { name: 'September 2026' })).toBeInTheDocument()
    expect(within(box).getByRole('button', { name: 'Previous month' })).toBeDisabled()
    expect(within(box).getByRole('button', { name: 'Next month' })).toBeEnabled()
    await step(box, 'Next month', 2)
    expect(within(box).getByRole('table', { name: 'November 2026' })).toBeInTheDocument()
    expect(within(box).getByRole('button', { name: 'Next month' })).toBeDisabled()
    expect(sent.filter((each) => each.path === '/api/v1/market/days?source=index:NIFTY')).toHaveLength(1)
  })

  it('says each day in words: data, seconds, axis untrusted, in the replay store, expiry, no file, weekend, outside the archive', async () => {
    withDays()
    const box = await calendar()
    const november = within(box).getByRole('table', { name: 'November 2026' })
    expect(within(november).getByRole('link', { name: '2026-11-03: data, seconds, in the replay store, expiry day. Replay NIFTY on this day' })).toHaveTextContent('3')
    expect(within(november).getByRole('cell', { name: '2026-11-04: outside the archive' })).toHaveTextContent('4')
    const beyond = within(november).getByRole('cell', { name: '2026-11-10: outside the archive' })
    expect(beyond.querySelectorAll('[aria-hidden="true"]')).toHaveLength(0)
    await step(box, 'Previous month')
    const october = within(box).getByRole('table', { name: 'October 2026' })
    expect(within(october).getByRole('link', { name: '2026-10-19: data, seconds, in the replay store. Replay NIFTY on this day' })).toHaveTextContent('19')
    const untrusted = within(october).getByRole('cell', { name: '2026-10-20: axis untrusted, seconds, expiry day' })
    expect(untrusted).toHaveTextContent('20')
    expect(within(untrusted).getByText('!')).toHaveAttribute('aria-hidden', 'true')
    const trusted = within(october).getByRole('link', { name: '2026-10-21: data, seconds. Replay NIFTY on this day' })
    expect(trusted).toHaveTextContent('21')
    expect(within(trusted).queryByText('!')).toBeNull()
    expect(within(october).getByRole('cell', { name: `2026-10-22: ${NO_FILE}` })).toHaveTextContent('22')
    expect(within(october).getByRole('cell', { name: '2026-10-24: weekend' })).toHaveTextContent('24')
    expect(within(october).getByRole('cell', { name: `2026-10-27: ${NO_FILE}` })).toHaveTextContent('27')
    expect(within(october).getAllByRole('link')).toHaveLength(2)
    await step(box, 'Previous month')
    const september = within(box).getByRole('table', { name: 'September 2026' })
    expect(within(september).getByRole('cell', { name: '2026-09-29: outside the archive' })).toHaveTextContent('29')
    expect(within(september).getByRole('link', { name: '2026-09-30: data, seconds, expiry day. Replay NIFTY on this day' })).toHaveTextContent('30')
  })

  it('keys every colour and mark in a legend, in words', async () => {
    withDays()
    const box = await calendar()
    const legend = within(box).getByRole('list', { name: 'Legend' })
    const items = within(legend).getAllByRole('listitem')
    expect(items.map((item) => item.lastElementChild?.textContent)).toEqual([
      'Data: the day is held as seconds with a trusted strike axis, or as minutes; choose the day to replay it',
      "Seconds: the archive holds the day's per-second file",
      "Minutes: FYERS's stored 1-minute candles hold the day; the replay opens it as minutes",
      'Axis untrusted: a schema-1 day whose strikes may be wrong, so runs leave it out unless asked and the replay does not open its seconds',
      'In the replay store: replays and runs read it from the store, faster than from the archive',
      "Expiry day: the underlying's nearest options expire that day, as that day's own option chain names them",
      'No file (a holiday or not saved): a weekday within the range held that neither the archive nor the minute candles hold',
    ])
    expect(items[3].firstElementChild).toHaveAttribute('aria-hidden', 'true')
    expect(items[3].firstElementChild).toHaveTextContent('!')
  })

  it('opens the replay of a day with data for its underlying, and offers none of a day whose axis is untrusted', async () => {
    const { router } = withDays()
    const box = await calendar()
    await step(box, 'Previous month')
    const october = within(box).getByRole('table', { name: 'October 2026' })
    expect(within(within(october).getByRole('cell', { name: '2026-10-20: axis untrusted, seconds, expiry day' })).queryByRole('link')).toBeNull()
    await userEvent.click(within(october).getByRole('link', { name: '2026-10-19: data, seconds, in the replay store. Replay NIFTY on this day' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/replay'))
    expect(router.state.location.search).toEqual({ date: '2026-10-19', underlying: 'NIFTY' })
  })

  it('lists the underlyings with an option chain, NIFTY first, and shows the one chosen from its own newest month', async () => {
    withDays({ [BANKNIFTY_DAYS]: json({ days: [day('2026-08-14'), day('2026-08-13')] }) })
    const box = await calendar()
    const picker = within(box).getByRole('combobox', { name: 'Underlying' })
    expect(within(picker).getAllByRole('option').map((option) => option.textContent)).toEqual(['NIFTY', 'BANKNIFTY'])
    expect(picker).toHaveValue('NIFTY')
    await step(box, 'Previous month')
    await userEvent.selectOptions(picker, 'BANKNIFTY')
    expect(await within(box).findByRole('table', { name: 'August 2026' })).toBeInTheDocument()
    expect(within(box).getByRole('button', { name: 'Previous month' })).toBeDisabled()
    expect(within(box).getByRole('button', { name: 'Next month' })).toBeDisabled()
    expect(within(box).getByRole('link', { name: '2026-08-14: data, seconds. Replay BANKNIFTY on this day' })).toBeInTheDocument()
    expect(within(box).getByRole('cell', { name: '2026-08-12: outside the archive' })).toBeInTheDocument()
  })

  it('says so when the catalogue holds no underlying with an option chain', async () => {
    const { sent } = renderHome()
    const box = await screen.findByRole('region', { name: 'Data calendar' })
    expect(within(box).getByText('The archive holds no index option chain yet.')).toBeInTheDocument()
    expect(within(box).getByRole('combobox', { name: 'Underlying' })).toBeDisabled()
    expect(within(box).queryByRole('table')).not.toBeInTheDocument()
    expect(sent.some((each) => each.path.startsWith('/api/v1/market/days'))).toBe(false)
  })

  it('names a failed read of the days, and draws no month for it', async () => {
    withDays({ [NIFTY_DAYS]: json({ error: { code: 'internal', message: 'the server failed' } }, 500) })
    const box = await screen.findByRole('region', { name: 'Data calendar' })
    expect(await within(box).findByRole('alert')).toHaveTextContent("NIFTY's days in the archive could not be read: the server failed")
    expect(within(box).getByRole('button', { name: 'Read the days again' })).toBeInTheDocument()
    expect(within(box).queryByRole('table')).not.toBeInTheDocument()
  })

  it('names a failed read of the catalogue beside a disabled picker, and reads it again when asked', async () => {
    const catalogue = switchable(json(CHAINS))
    catalogue.fail(true)
    withDays({ [CATALOGUE_PATH]: catalogue.route })
    const box = await screen.findByRole('region', { name: 'Data calendar' })
    expect(await within(box).findByRole('alert')).toHaveTextContent("The archive's catalogue could not be read: the server failed")
    expect(within(box).getByRole('combobox', { name: 'Underlying' })).toBeDisabled()
    catalogue.fail(false)
    await userEvent.click(within(box).getByRole('button', { name: 'Read the catalogue again' }))
    expect(await within(box).findByRole('table', { name: 'November 2026' })).toBeInTheDocument()
    expect(within(box).getByRole('combobox', { name: 'Underlying' })).toHaveValue('NIFTY')
    expect(within(box).queryByRole('alert')).not.toBeInTheDocument()
  })

  it('disables both steps for an archive of one day', async () => {
    withDays({ [NIFTY_DAYS]: json({ days: [day('2026-10-19')] }) })
    const box = await calendar()
    expect(within(box).getByRole('table', { name: 'October 2026' })).toBeInTheDocument()
    expect(within(box).getByRole('button', { name: 'Previous month' })).toBeDisabled()
    expect(within(box).getByRole('button', { name: 'Next month' })).toBeDisabled()
  })

  it('keeps the month shown when a later read of the days fails, and says it is as last read', async () => {
    const days = switchable(json({ days: DAYS }))
    const { client } = withDays({ [NIFTY_DAYS]: days.route })
    const box = await calendar()
    await step(box, 'Previous month')
    days.fail(true)
    await act(() => client.refetchQueries({ queryKey: ['market', 'days', 'index:NIFTY'] }))
    expect(
      await within(box).findByText("NIFTY's days in the archive could not be read again (the server failed); this is as it was last read."),
    ).toBeInTheDocument()
    expect(within(box).getByRole('table', { name: 'October 2026' })).toBeInTheDocument()
    expect(within(box).queryByRole('alert')).not.toBeInTheDocument()
  })
})

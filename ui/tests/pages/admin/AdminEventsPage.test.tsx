import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { renderAt } from '../../support/routed'
import { changes, confirmChange, json } from './serve'

const EVENTS = '/api/v1/admin/market-events'
const LIST = `GET ${EVENTS}?limit=100`
const event = (id: number, description: string, underlying: string | null = null) => ({
  id,
  date: '2027-02-01',
  kind: 'budget',
  description,
  source: 'Lok Sabha notice',
  underlying,
  entered_by: { id: 'u1', username: 'admin' },
  entered_ts: 0,
})
const page = (items: unknown[], next: string | null = null, total = items.length) =>
  json({ items, next_cursor: next, total })
const SPANS = '/api/v1/admin/market-event-spans'
const span = (id: number, first_day: string, last_day: string) => ({
  id,
  first_day,
  last_day,
  source: 'RBI and Budget calendars',
  entered_by: { username: 'admin' },
  entered_ts: 0,
})
const noSpans = { [`GET ${SPANS}`]: json({ items: [] }) }

describe('AdminEventsPage', () => {
  it('lists the calendar with who entered each event', async () => {
    renderAt('/admin/events', { ...noSpans, [LIST]: page([event(4, 'Union budget')]) })
    const row = (await screen.findByRole('cell', { name: 'Union budget' })).closest('tr') as HTMLElement
    expect(within(row).getByText('2027-02-01')).toBeInTheDocument()
    expect(within(row).getByText('budget')).toBeInTheDocument()
    expect(within(row).getByText('Lok Sabha notice')).toBeInTheDocument()
    expect(within(row).getByText('admin')).toBeInTheDocument()
  })

  it('enters an event after naming it', async () => {
    const { sent } = renderAt('/admin/events', {
      ...noSpans,
      [LIST]: page([]),
      [`POST ${EVENTS}`]: json(event(5, 'Policy day'), 201),
    })
    expect(await screen.findByText('No event is entered')).toBeInTheDocument()
    fireEvent.change(screen.getByLabelText('Date'), { target: { value: '2027-02-05' } })
    await userEvent.selectOptions(screen.getByLabelText('Kind'), 'policy')
    await userEvent.type(screen.getByLabelText('Description'), 'Policy day')
    await userEvent.type(screen.getByLabelText('Source'), 'RBI calendar')
    await userEvent.click(screen.getByRole('button', { name: 'Enter the event' }))
    expect(changes(sent)).toEqual([])
    await confirmChange('Enter the policy event on 2027-02-05, Policy day')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toEqual({
      method: 'POST',
      path: EVENTS,
      csrf: 'the-csrf',
      body: { date: '2027-02-05', kind: 'policy', description: 'Policy day', source: 'RBI calendar' },
    })
    await waitFor(() => expect(screen.getByLabelText('Description')).toHaveValue(''))
  })

  it('names each event’s underlying, or every underlying', async () => {
    renderAt('/admin/events', { ...noSpans, [LIST]: page([event(4, 'Union budget'), event(5, 'Q3 results', 'TCS')]) })
    const budget = (await screen.findByRole('cell', { name: 'Union budget' })).closest('tr') as HTMLElement
    expect(within(budget).getByText('every underlying')).toBeInTheDocument()
    const results = screen.getByRole('cell', { name: 'Q3 results' }).closest('tr') as HTMLElement
    expect(within(results).getByText('TCS')).toBeInTheDocument()
  })

  it('enters an event for one underlying after naming it', async () => {
    const { sent } = renderAt('/admin/events', {
      ...noSpans,
      [LIST]: page([]),
      [`POST ${EVENTS}`]: json(event(6, 'Q3 results', 'TCS'), 201),
    })
    fireEvent.change(await screen.findByLabelText('Date'), { target: { value: '2027-01-09' } })
    await userEvent.selectOptions(screen.getByLabelText('Kind'), 'results')
    await userEvent.type(screen.getByLabelText('Description'), 'Q3 results')
    await userEvent.type(screen.getByLabelText('Source'), 'NSE corporate announcements')
    await userEvent.type(screen.getByLabelText('Underlying (blank for every underlying)'), ' TCS ')
    await userEvent.click(screen.getByRole('button', { name: 'Enter the event' }))
    await confirmChange('Enter the results event on 2027-01-09 for TCS, Q3 results')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({
      date: '2027-01-09',
      kind: 'results',
      description: 'Q3 results',
      source: 'NSE corporate announcements',
      underlying: 'TCS',
    })
  })

  it('shows the refusal of an event already entered', async () => {
    renderAt('/admin/events', {
      ...noSpans,
      [LIST]: page([]),
      [`POST ${EVENTS}`]: json({ error: { code: 'conflict', message: 'a row for 2027-02-05 policy Policy day exists' } }, 409),
    })
    fireEvent.change(await screen.findByLabelText('Date'), { target: { value: '2027-02-05' } })
    await userEvent.type(screen.getByLabelText('Description'), 'Policy day')
    await userEvent.type(screen.getByLabelText('Source'), 'RBI calendar')
    await userEvent.click(screen.getByRole('button', { name: 'Enter the event' }))
    await confirmChange('Policy day')
    expect(await screen.findByRole('alert')).toHaveTextContent('a row for 2027-02-05 policy Policy day exists')
  })

  it('removes an event after naming it', async () => {
    const { sent } = renderAt('/admin/events', {
      ...noSpans,
      [LIST]: page([event(4, 'Union budget')]),
      [`DELETE ${EVENTS}/4`]: () => new Response(null, { status: 204 }),
    })
    await userEvent.click(await screen.findByRole('button', { name: 'Remove Union budget' }))
    await confirmChange('Remove the budget event on 2027-02-01, Union budget')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toEqual({ method: 'DELETE', path: `${EVENTS}/4`, csrf: 'the-csrf', body: undefined })
  })

  it('reads the calendar a page at a time', async () => {
    renderAt('/admin/events', {
      ...noSpans,
      [LIST]: page([event(4, 'Union budget')], 'next', 2),
      [`${LIST}&cursor=next`]: page([event(3, 'Election result')], null, 2),
    })
    expect(await screen.findByText('1 of 2 events')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Show more' }))
    expect(await screen.findByRole('cell', { name: 'Election result' })).toBeInTheDocument()
  })

  it('says no day is covered until a span is entered', async () => {
    renderAt('/admin/events', { ...noSpans, [LIST]: page([]) })
    expect(
      await screen.findByText('No span is entered, so P&L by event day reads unknown on every day no event lists'),
    ).toBeInTheDocument()
  })

  it('lists each span the calendar holds in full, with its source', async () => {
    renderAt('/admin/events', {
      [LIST]: page([]),
      [`GET ${SPANS}`]: json({ items: [span(2, '2026-01-01', '2026-12-31')] }),
    })
    const spans = await screen.findByRole('table', { name: 'Spans listed in full' })
    const row = within(spans).getByText('2026-01-01').closest('tr') as HTMLElement
    expect(within(row).getByText('2026-12-31')).toBeInTheDocument()
    expect(within(row).getByText('RBI and Budget calendars')).toBeInTheDocument()
  })

  it('enters a span after naming it', async () => {
    const { sent } = renderAt('/admin/events', {
      ...noSpans,
      [LIST]: page([]),
      [`POST ${SPANS}`]: json(span(3, '2026-01-01', '2026-06-30'), 201),
    })
    const form = await screen.findByRole('form', { name: 'Enter a span listed in full' })
    fireEvent.change(within(form).getByLabelText('First day'), { target: { value: '2026-01-01' } })
    fireEvent.change(within(form).getByLabelText('Last day'), { target: { value: '2026-06-30' } })
    await userEvent.type(within(form).getByLabelText('Source of the span'), ' RBI and Budget calendars ')
    await userEvent.click(within(form).getByRole('button', { name: 'Enter the span' }))
    await confirmChange('Enter 2026-01-01 to 2026-06-30 as listed in full')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toEqual({
      method: 'POST',
      path: SPANS,
      csrf: 'the-csrf',
      body: { first_day: '2026-01-01', last_day: '2026-06-30', source: 'RBI and Budget calendars' },
    })
  })

  it('removes a span after naming it', async () => {
    const { sent } = renderAt('/admin/events', {
      [LIST]: page([]),
      [`GET ${SPANS}`]: json({ items: [span(2, '2026-01-01', '2026-12-31')] }),
      [`DELETE ${SPANS}/2`]: () => new Response(null, { status: 204 }),
    })
    await userEvent.click(await screen.findByRole('button', { name: 'Remove the span 2026-01-01 to 2026-12-31' }))
    await confirmChange('Remove the span 2026-01-01 to 2026-12-31')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toEqual({ method: 'DELETE', path: `${SPANS}/2`, csrf: 'the-csrf', body: undefined })
  })
})

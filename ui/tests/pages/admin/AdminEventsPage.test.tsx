import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { renderAt } from '../../support/routed'
import { changes, confirmChange, json } from './serve'

const EVENTS = '/api/v1/admin/market-events'
const LIST = `GET ${EVENTS}?limit=100`
const event = (id: number, description: string) => ({
  id,
  date: '2027-02-01',
  kind: 'budget',
  description,
  source: 'Lok Sabha notice',
  entered_by: { id: 'u1', username: 'admin' },
  entered_ts: 0,
})
const page = (items: unknown[], next: string | null = null, total = items.length) =>
  json({ items, next_cursor: next, total })

describe('AdminEventsPage', () => {
  it('lists the calendar with who entered each event', async () => {
    renderAt('/admin/events', { [LIST]: page([event(4, 'Union budget')]) })
    const row = (await screen.findByRole('cell', { name: 'Union budget' })).closest('tr') as HTMLElement
    expect(within(row).getByText('2027-02-01')).toBeInTheDocument()
    expect(within(row).getByText('budget')).toBeInTheDocument()
    expect(within(row).getByText('Lok Sabha notice')).toBeInTheDocument()
    expect(within(row).getByText('admin')).toBeInTheDocument()
  })

  it('enters an event after naming it', async () => {
    const { sent } = renderAt('/admin/events', {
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

  it('shows the refusal of an event already entered', async () => {
    renderAt('/admin/events', {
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
      [LIST]: page([event(4, 'Union budget')], 'next', 2),
      [`${LIST}&cursor=next`]: page([event(3, 'Election result')], null, 2),
    })
    expect(await screen.findByText('1 of 2 events')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Show more' }))
    expect(await screen.findByRole('cell', { name: 'Election result' })).toBeInTheDocument()
  })
})

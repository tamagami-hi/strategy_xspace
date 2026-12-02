import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { useState } from 'react'
import { describe, expect, it } from 'vitest'
import { UserPicker } from '../../src/components/UserPicker'
import { json, renderWithClient, serve } from '../pages/admin/serve'

const DIRECTORY = 'GET /api/v1/users/directory'
const USERS = {
  items: [
    { id: 'u2', username: 'bob' },
    { id: 'u3', username: 'cam' },
    { id: 'u4', username: 'dee' },
  ],
}

function Picked() {
  const [chosen, setChosen] = useState<readonly string[]>([])
  return <UserPicker label="Share with" chosen={chosen} onChange={setChosen} />
}

async function picker() {
  return within(await screen.findByRole('group', { name: 'Share with' }))
}

function names(boxes: HTMLElement[]) {
  return boxes.map((box) => box.closest('label')?.textContent)
}

describe('the user picker', () => {
  it('lists the active users by name and picks several, with no name typed', async () => {
    serve({ [DIRECTORY]: json(USERS) })
    renderWithClient(<Picked />)
    const list = await picker()
    expect(names(await list.findAllByRole('checkbox'))).toEqual(['bob', 'cam', 'dee'])
    expect(list.getByText('Nobody chosen')).toBeInTheDocument()
    await userEvent.click(list.getByRole('checkbox', { name: 'dee' }))
    await userEvent.click(list.getByRole('checkbox', { name: 'bob' }))
    expect(list.getByText('2 chosen: dee, bob')).toBeInTheDocument()
    await userEvent.click(list.getByRole('checkbox', { name: 'dee' }))
    expect(list.getByText('1 chosen: bob')).toBeInTheDocument()
    expect(list.getByRole('checkbox', { name: 'bob' })).toBeChecked()
    expect(list.getByRole('checkbox', { name: 'dee' })).not.toBeChecked()
  })

  it('narrows the list by the words typed and keeps who is chosen', async () => {
    serve({ [DIRECTORY]: json(USERS) })
    renderWithClient(<Picked />)
    const list = await picker()
    await userEvent.click(await list.findByRole('checkbox', { name: 'dee' }))
    await userEvent.type(list.getByRole('searchbox', { name: 'Find a user' }), 'CA')
    expect(names(list.getAllByRole('checkbox'))).toEqual(['cam'])
    expect(list.getByText('1 chosen: dee')).toBeInTheDocument()
    await userEvent.type(list.getByRole('searchbox', { name: 'Find a user' }), 'zz')
    expect(list.queryAllByRole('checkbox')).toEqual([])
    expect(list.getByText('No user matches')).toBeInTheDocument()
  })

  it('says when there is no other active user', async () => {
    serve({ [DIRECTORY]: json({ items: [] }) })
    renderWithClient(<Picked />)
    expect(await (await picker()).findByText('No other active user')).toBeInTheDocument()
  })

  it('says why the users cannot be read', async () => {
    serve({ [DIRECTORY]: json({ error: { code: 'internal', message: 'the database is unavailable' } }, 500) })
    renderWithClient(<Picked />)
    expect(await (await picker()).findByRole('alert')).toHaveTextContent('the database is unavailable')
  })
})

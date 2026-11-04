import { screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { json } from '../admin/serve'
import { SHARED_PATH, page, shared } from '../runs/fixtures'
import { renderAt } from '../../support/routed'

describe('shared with me', () => {
  it('lists each shared run with its owner, its strategy, when it was shared and its headline metrics', async () => {
    renderAt('/shared', { [SHARED_PATH]: json(page([shared('x1')])) })
    const link = await screen.findByRole('link', { name: 'shared x1' })
    expect(link).toHaveAttribute('href', '/runs/x1')
    const table = screen.getByRole('table', { name: 'Shared with me' })
    expect(table).toHaveTextContent('bea')
    expect(table).toHaveTextContent('iron fly')
    expect(table).toHaveTextContent('2026-10-30 15:40')
    expect(table).toHaveTextContent('-₹50.00 excl. brokerage, 7 days')
    expect(screen.getByText("Each opens read-only; each figure is the run's base view")).toBeInTheDocument()
  })

  it('shows the newest share first and a run with no metrics yet as blank', async () => {
    renderAt('/shared', {
      [SHARED_PATH]: json(page([shared('x1'), shared('x2', { metrics: null })])),
    })
    await screen.findByRole('link', { name: 'shared x2' })
    const table = screen.getByRole('table', { name: 'Shared with me' })
    const names = within(table).getAllByRole('link').map((link) => link.textContent)
    expect(names).toEqual(['shared x2', 'shared x1'])
    const row = screen.getByRole('link', { name: 'shared x2' }).closest('tr')
    expect(row).not.toHaveTextContent('₹')
  })

  it('says when nothing is shared, and why the list could not be read', async () => {
    renderAt('/shared', { [SHARED_PATH]: json(page([])) })
    expect(await screen.findByText('Nothing is shared with you')).toBeInTheDocument()
  })

  it('shows why the list could not be read', async () => {
    renderAt('/shared', { [SHARED_PATH]: json({ error: { code: 'internal', message: 'try again' } }, 500) })
    expect(await screen.findByRole('alert')).toHaveTextContent('try again')
  })
})

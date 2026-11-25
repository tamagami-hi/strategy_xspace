import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { json } from '../pages/admin/serve'
import { straddle } from '../../src/builder/draft'
import { renderAt } from '../support/routed'
import { CATALOGUE } from './catalogue'

export const VALIDATE = '/api/v1/strategies/validate'
const ROUTES = { 'GET /api/v1/market/underlyings': json(CATALOGUE) }

export function preview() {
  return JSON.parse(screen.getByLabelText('The document as JSON').textContent ?? '{}')
}

export function section(name: string) {
  return within(screen.getByRole('group', { name }))
}

export async function more(name: string) {
  await userEvent.click(section(name).getByRole('button', { name: /^More options/ }))
}

export async function openLeg(name: string) {
  const row = within(screen.getByRole('group', { name }))
  await userEvent.click(row.getByRole('button', { name: 'Stops, targets and re-entry' }))
  return row
}

export async function begin() {
  const [nifty] = await screen.findAllByRole('radio', { name: 'NIFTY' })
  await userEvent.click(nifty)
  await userEvent.type(screen.getByLabelText('Name'), straddle().name)
}

export async function open(routes = {}) {
  const rendered = renderAt('/strategies/new', { ...ROUTES, ...routes })
  await begin()
  return rendered
}

export async function type(field: HTMLElement, text: string) {
  await userEvent.clear(field)
  await userEvent.type(field, text)
}

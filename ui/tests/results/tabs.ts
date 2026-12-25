import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'

const PARTS = 'What to list'

export async function openTab(name: string) {
  await userEvent.click(await screen.findByRole('tab', { name }))
  return screen.findByRole('tabpanel', { name })
}

export async function openPart(name: 'Trades' | 'Days' | 'Paths and exits' | 'Events') {
  const panel = await openTab('Trades')
  await userEvent.click(within(within(panel).getByRole('group', { name: PARTS })).getByRole('button', { name }))
  return panel
}

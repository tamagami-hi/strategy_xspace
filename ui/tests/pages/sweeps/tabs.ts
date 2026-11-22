import { screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'

export async function openTab(name: string) {
  await userEvent.click(await screen.findByRole('tab', { name }))
}

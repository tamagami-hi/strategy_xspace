import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { useConfirm } from '../../../src/pages/admin/Confirm'

function Asking({ act }: { act: () => void }) {
  const { ask, question } = useConfirm()
  return (
    <>
      <button type="button" onClick={() => ask('Remove the NSE holiday on 2026-11-09', act)}>
        Remove
      </button>
      {question}
    </>
  )
}

async function asked(act: () => void) {
  render(<Asking act={act} />)
  await userEvent.click(screen.getByRole('button', { name: 'Remove' }))
  return screen.getByRole('alertdialog', { name: 'Confirm the change' })
}

describe('useConfirm', () => {
  it('names what changes and changes nothing until it is confirmed', async () => {
    const act = vi.fn()
    const dialog = await asked(act)
    expect(dialog).toHaveTextContent('Remove the NSE holiday on 2026-11-09')
    expect(act).not.toHaveBeenCalled()
    await userEvent.click(within(dialog).getByRole('button', { name: 'Confirm' }))
    expect(act).toHaveBeenCalledOnce()
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
  })

  it('changes nothing when it is cancelled, by the button or by Escape', async () => {
    const act = vi.fn()
    const dialog = await asked(act)
    await userEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }))
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Remove' }))
    expect(within(screen.getByRole('alertdialog')).getByRole('button', { name: 'Cancel' })).toHaveFocus()
    await userEvent.keyboard('{Escape}')
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
    expect(act).not.toHaveBeenCalled()
  })
})

import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { useState } from 'react'
import { describe, expect, it, vi } from 'vitest'
import { ApiError } from '../../src/api/client'
import { RemoveDialog } from '../../src/components/RemoveDialog'

const QUESTION = 'Remove the run "straddle Oct"?'
const ACTION = 'Remove the run'
const GONE = 'Nothing was removed: this run is already gone.'
const IDLE = { isPending: false, error: null }

interface Shown {
  removal?: { isPending: boolean; error: Error | null }
  allowed?: boolean
  onConfirm?: () => void
}

function Page({ removal = IDLE, allowed, onConfirm = vi.fn() }: Shown) {
  const [open, setOpen] = useState(false)
  return (
    <>
      <button type="button" onClick={() => setOpen(true)}>
        Ask
      </button>
      {open && (
        <RemoveDialog
          question={QUESTION}
          action={ACTION}
          gone={GONE}
          removal={removal}
          allowed={allowed}
          onConfirm={onConfirm}
          onClose={() => setOpen(false)}
        >
          <p>Its results go with it.</p>
        </RemoveDialog>
      )}
    </>
  )
}

async function asked(shown: Shown = {}) {
  render(<Page {...shown} />)
  await userEvent.click(screen.getByRole('button', { name: 'Ask' }))
  return within(screen.getByRole('alertdialog', { name: QUESTION }))
}

describe('the question every removal asks', () => {
  it('names the thing, says what goes and that it cannot be undone, with the focus on Cancel', async () => {
    const onConfirm = vi.fn()
    const dialog = await asked({ onConfirm })
    expect(dialog.getByText('Its results go with it.')).toBeInTheDocument()
    expect(dialog.getByText('This cannot be undone.')).toBeInTheDocument()
    expect(dialog.getByRole('button', { name: 'Cancel' })).toHaveFocus()
    expect(dialog.getByRole('button', { name: ACTION })).toHaveAttribute('data-variant', 'danger')
    expect(onConfirm).not.toHaveBeenCalled()
  })

  it('confirms only by the button that says what it does', async () => {
    const onConfirm = vi.fn()
    const dialog = await asked({ onConfirm })
    await userEvent.click(dialog.getByRole('button', { name: ACTION }))
    expect(onConfirm).toHaveBeenCalledOnce()
  })

  it.each([
    ['Cancel', () => userEvent.click(screen.getByRole('button', { name: 'Cancel' }))],
    ['Escape', () => userEvent.keyboard('{Escape}')],
  ])('closes on %s, gives the focus back and confirms nothing', async (_, close) => {
    const onConfirm = vi.fn()
    await asked({ onConfirm })
    await close()
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Ask' })).toHaveFocus()
    expect(onConfirm).not.toHaveBeenCalled()
  })

  it('is busy while the removal is sent: it says so, sends nothing twice and does not close', async () => {
    const onConfirm = vi.fn()
    const dialog = await asked({ onConfirm, removal: { isPending: true, error: null } })
    const busy = dialog.getByRole('button', { name: 'Removing…' })
    expect(busy).toHaveAttribute('aria-disabled', 'true')
    expect(dialog.getByRole('button', { name: 'Cancel' })).toHaveAttribute('aria-disabled', 'true')
    await userEvent.click(busy)
    await userEvent.click(dialog.getByRole('button', { name: 'Cancel' }))
    await userEvent.keyboard('{Escape}')
    expect(onConfirm).not.toHaveBeenCalled()
    expect(screen.getByRole('alertdialog', { name: QUESTION })).toBeInTheDocument()
  })

  it("shows the server's refusal as it is, with each of its details, and stays to be answered", async () => {
    const details = [
      { kind: 'run', id: 'r9', name: 'the last look', problem: "this run is its strategy's hold-out spend" },
      { path: 'name', problem: 'too long' },
    ]
    const dialog = await asked({ removal: { isPending: false, error: new ApiError(409, 'conflict', 'it stays', details) } })
    const alert = dialog.getByRole('alert')
    expect(within(alert).getByText('it stays')).toBeInTheDocument()
    expect(within(alert).getAllByRole('listitem').map((item) => item.textContent)).toEqual([
      "run the last look: this run is its strategy's hold-out spend",
      'name: too long',
    ])
    expect(alert).not.toHaveTextContent('r9')
    expect(dialog.getByRole('button', { name: ACTION })).not.toHaveAttribute('aria-disabled')
  })

  it('says in its own words that the thing is already gone, never a bare "not found"', async () => {
    const dialog = await asked({ removal: { isPending: false, error: new ApiError(404, 'not_found', 'not found') } })
    expect(dialog.getByRole('alert')).toHaveTextContent(GONE)
    expect(dialog.getByRole('alert')).not.toHaveTextContent('not found')
  })

  it('offers no removal that cannot be made, and then promises nothing', async () => {
    const dialog = await asked({ allowed: false })
    expect(dialog.queryByRole('button', { name: ACTION })).not.toBeInTheDocument()
    expect(dialog.queryByText('This cannot be undone.')).not.toBeInTheDocument()
    expect(dialog.getByRole('button', { name: 'Cancel' })).toHaveFocus()
  })
})

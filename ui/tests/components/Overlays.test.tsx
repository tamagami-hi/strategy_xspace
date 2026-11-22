import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { useState } from 'react'
import { describe, expect, it, vi } from 'vitest'
import { Dialog } from '../../src/components/Dialog'
import { Drawer } from '../../src/components/Drawer'
import { Menu } from '../../src/components/Menu'
import { HelpTip } from '../../src/components/Tooltip'

function Opens({ kind }: { kind: 'dialog' | 'drawer' }) {
  const [open, setOpen] = useState(false)
  const body = (
    <>
      <label>
        Username
        <input />
      </label>
      <button type="button">Share with them</button>
    </>
  )
  return (
    <>
      <button type="button" onClick={() => setOpen(true)}>
        Open
      </button>
      {kind === 'dialog' ? (
        <Dialog title="Share" open={open} onClose={() => setOpen(false)}>
          {body}
        </Dialog>
      ) : (
        <Drawer label="Adjust" open={open} onClose={() => setOpen(false)}>
          {body}
        </Drawer>
      )}
    </>
  )
}

describe.each(['dialog', 'drawer'] as const)('a modal %s', (kind) => {
  it('takes the focus, keeps Tab inside, and gives the focus back on Escape', async () => {
    render(<Opens kind={kind} />)
    const opener = screen.getByRole('button', { name: 'Open' })
    await userEvent.click(opener)
    const modal = screen.getByRole('dialog')
    expect(modal).toHaveAttribute('aria-modal', 'true')
    expect(screen.getByRole('button', { name: 'Close' })).toHaveFocus()
    await userEvent.tab()
    expect(screen.getByLabelText('Username')).toHaveFocus()
    await userEvent.tab()
    expect(screen.getByRole('button', { name: 'Share with them' })).toHaveFocus()
    await userEvent.tab()
    expect(screen.getByRole('button', { name: 'Close' })).toHaveFocus()
    await userEvent.tab({ shift: true })
    expect(screen.getByRole('button', { name: 'Share with them' })).toHaveFocus()
    await userEvent.keyboard('{Escape}')
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    expect(opener).toHaveFocus()
  })

  it('closes by its close button', async () => {
    render(<Opens kind={kind} />)
    await userEvent.click(screen.getByRole('button', { name: 'Open' }))
    await userEvent.click(screen.getByRole('button', { name: 'Close' }))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
  })
})

describe('Menu', () => {
  it('opens from the keyboard, moves with the arrows, Home and End, and acts on a choice', async () => {
    const remove = vi.fn()
    render(
      <Menu
        label="More actions"
        button="More"
        items={[
          { label: 'Rename', onSelect: vi.fn(), disabled: true },
          { label: 'Delete', onSelect: remove, danger: true },
        ]}
      />,
    )
    const trigger = screen.getByRole('button', { name: 'More actions' })
    expect(trigger).toHaveAttribute('aria-haspopup', 'menu')
    trigger.focus()
    await userEvent.keyboard('{ArrowDown}')
    expect(trigger).toHaveAttribute('aria-expanded', 'true')
    expect(screen.getByRole('menuitem', { name: 'Delete' })).toHaveFocus()
    await userEvent.keyboard('{Home}')
    expect(screen.getByRole('menuitem', { name: 'Delete' })).toHaveFocus()
    await userEvent.click(screen.getByRole('menuitem', { name: 'Rename' }))
    expect(screen.getByRole('menu')).toBeInTheDocument()
    await userEvent.keyboard('{End}')
    await userEvent.keyboard('{Enter}')
    expect(remove).toHaveBeenCalledOnce()
    expect(screen.queryByRole('menu')).not.toBeInTheDocument()
    expect(trigger).toHaveFocus()
  })

  it('closes on a click outside it and on Tab', async () => {
    render(
      <>
        <Menu label="More actions" button="More" items={[{ label: 'Delete', onSelect: vi.fn() }]} />
        <p>elsewhere</p>
      </>,
    )
    await userEvent.click(screen.getByRole('button', { name: 'More actions' }))
    await userEvent.click(screen.getByText('elsewhere'))
    expect(screen.queryByRole('menu')).not.toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'More actions' }))
    await userEvent.tab()
    expect(screen.queryByRole('menu')).not.toBeInTheDocument()
  })
})

describe('HelpTip', () => {
  it('describes its button, shows on hover and focus, and hides on Escape', async () => {
    render(<HelpTip about="Net P&L" text="What the strategy made after charges" />)
    const button = screen.getByRole('button', { name: 'About Net P&L' })
    expect(button).toHaveAccessibleDescription('What the strategy made after charges')
    const tip = screen.getByRole('tooltip', { hidden: true })
    expect(tip).not.toHaveAttribute('data-shown')
    await userEvent.hover(button)
    expect(tip).toHaveAttribute('data-shown', 'true')
    await userEvent.unhover(button)
    expect(tip).not.toHaveAttribute('data-shown')
    await userEvent.tab()
    expect(button).toHaveFocus()
    expect(tip).toHaveAttribute('data-shown', 'true')
    await userEvent.keyboard('{Escape}')
    expect(tip).not.toHaveAttribute('data-shown')
  })
})

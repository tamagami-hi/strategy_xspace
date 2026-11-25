import { fireEvent, render, screen } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { useKeys } from '../../src/replay/useKeys'
import type { ReplayMoves } from '../../src/replay/useReplayMoves'

const toggle = vi.fn<ReplayMoves['toggle']>()
const by = vi.fn<ReplayMoves['by']>()

function Page({ moves = { toggle, by } }: { moves?: Pick<ReplayMoves, 'toggle' | 'by'> }) {
  useKeys(moves)
  return (
    <>
      <input aria-label="Find a security" />
      <select aria-label="Day" />
      <textarea aria-label="Note" />
      <input type="range" aria-label="Seek" />
      <div role="tablist" aria-label="Tabs">
        <button type="button" role="tab">
          One
        </button>
      </div>
      <button type="button">Pause</button>
      <div role="dialog" aria-label="The chain">
        <p>the chain</p>
      </div>
      <div role="alertdialog" aria-label="Confirm">
        <p>sure?</p>
      </div>
      <div role="menu" aria-label="Account">
        <p>sign out</p>
      </div>
      <p>the page</p>
    </>
  )
}

function press(key: string, target: Element = document.body, more: object = {}) {
  return fireEvent.keyDown(target, { key, ...more })
}

describe('useKeys', () => {
  beforeEach(() => vi.resetAllMocks())

  it('plays and pauses at Space, keeping the page from scrolling', () => {
    render(<Page />)
    expect(press(' ')).toBe(false)
    expect(toggle).toHaveBeenCalledOnce()
    expect(by).not.toHaveBeenCalled()
  })

  it.each([
    ['ArrowRight', false, 1],
    ['ArrowLeft', false, -1],
    ['ArrowRight', true, 60],
    ['ArrowLeft', true, -60],
  ])('moves at %s, with Shift %s, by %i seconds', (key, shiftKey, seconds) => {
    render(<Page />)
    expect(press(key, document.body, { shiftKey })).toBe(false)
    expect(by).toHaveBeenCalledExactlyOnceWith(seconds)
  })

  it('plays at Space on the slider, whose arrows stay its own', () => {
    render(<Page />)
    expect(press(' ', screen.getByLabelText('Seek'))).toBe(false)
    expect(toggle).toHaveBeenCalledOnce()
    expect(press('ArrowRight', screen.getByLabelText('Seek'))).toBe(true)
    expect(by).not.toHaveBeenCalled()
  })

  it('plays once for a Space held down, and leaves a key another has taken', () => {
    render(<Page />)
    press(' ')
    press(' ', document.body, { repeat: true })
    expect(toggle).toHaveBeenCalledOnce()
    const taken = new KeyboardEvent('keydown', { key: 'ArrowRight', cancelable: true })
    taken.preventDefault()
    window.dispatchEvent(taken)
    expect(by).not.toHaveBeenCalled()
  })

  it('leaves the arrows to a row of tabs', () => {
    render(<Page />)
    expect(press('ArrowRight', screen.getByRole('tab'))).toBe(true)
    expect(by).not.toHaveBeenCalled()
  })

  it.each(['Find a security', 'Day', 'Note'])('leaves the keys to %s while it is typed in', (name) => {
    render(<Page />)
    for (const key of [' ', 'ArrowRight', 'ArrowLeft']) {
      expect(press(key, screen.getByLabelText(name))).toBe(true)
    }
    expect(toggle).not.toHaveBeenCalled()
    expect(by).not.toHaveBeenCalled()
  })

  it.each(['the chain', 'sure?', 'sign out'])('leaves the keys to what is open over the page: %s', (text) => {
    render(<Page />)
    expect(press(' ', screen.getByText(text))).toBe(true)
    expect(press('ArrowRight', screen.getByText(text))).toBe(true)
    expect(toggle).not.toHaveBeenCalled()
    expect(by).not.toHaveBeenCalled()
  })

  it('leaves Space to a button, which it presses, and still moves from one', () => {
    render(<Page />)
    const button = screen.getByRole('button', { name: 'Pause' })
    expect(press(' ', button)).toBe(true)
    expect(toggle).not.toHaveBeenCalled()
    press('ArrowRight', button)
    expect(by).toHaveBeenCalledExactlyOnceWith(1)
  })

  it.each(['ctrlKey', 'metaKey', 'altKey'])('leaves a key pressed with %s to the browser', (held) => {
    render(<Page />)
    expect(press('ArrowLeft', document.body, { [held]: true })).toBe(true)
    expect(press(' ', document.body, { [held]: true })).toBe(true)
    expect(by).not.toHaveBeenCalled()
    expect(toggle).not.toHaveBeenCalled()
  })

  it('passes over every other key', () => {
    render(<Page />)
    for (const key of ['a', 'Enter', 'ArrowUp', 'Home', 'Tab']) {
      expect(press(key)).toBe(true)
    }
    expect(toggle).not.toHaveBeenCalled()
    expect(by).not.toHaveBeenCalled()
  })

  it('moves by the newest of its moves, and by none once the page is left', () => {
    const newer = { toggle: vi.fn(), by: vi.fn() }
    const { rerender, unmount } = render(<Page />)
    rerender(<Page moves={newer} />)
    press(' ')
    expect(newer.toggle).toHaveBeenCalledOnce()
    expect(toggle).not.toHaveBeenCalled()
    unmount()
    press(' ')
    expect(newer.toggle).toHaveBeenCalledOnce()
  })
})

import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { useRef, useState } from 'react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { Divider, SHARE_VARIABLE } from '../../src/whatif/Divider'
import { heldShare } from '../../src/whatif/share'

const LEFT = 200
const REM = 16
const WIDE = 100 * REM

const kept = { share: 65, told: [] as number[] }

function Page() {
  const box = useRef<HTMLDivElement>(null)
  const [share, setShare] = useState(kept.share)
  return (
    <div ref={box} data-testid="box">
      <Divider
        share={share}
        box={box}
        onShare={(next) => {
          kept.told.push(next)
          setShare(next)
        }}
      />
    </div>
  )
}

function show(width = WIDE) {
  document.documentElement.style.fontSize = `${REM}px`
  const captured = new Set<number>()
  Object.assign(HTMLElement.prototype, {
    setPointerCapture: (id: number) => captured.add(id),
    hasPointerCapture: (id: number) => captured.has(id),
  })
  render(<Page />)
  vi.spyOn(screen.getByTestId('box'), 'getBoundingClientRect').mockReturnValue(new DOMRect(LEFT, 0, width, 500))
  return screen.getByRole('separator', { name: 'The line between the big charts and the column' })
}

function drag(line: HTMLElement, ...places: number[]) {
  fireEvent.pointerDown(line, { pointerId: 1 })
  for (const place of places) {
    fireEvent.pointerMove(line, { pointerId: 1, clientX: LEFT + place * REM })
  }
}

beforeEach(() => {
  kept.told = []
  cleanup()
})

describe('the line between the two sides', () => {
  it('follows the pointer at once, and is told to the page only where it is let go', () => {
    const line = show()
    fireEvent.pointerMove(line, { pointerId: 1, clientX: LEFT + 30 * REM })
    expect(screen.getByTestId('box').style.getPropertyValue(SHARE_VARIABLE)).toBe('')
    drag(line, 60, 55)
    expect(screen.getByTestId('box').style.getPropertyValue(SHARE_VARIABLE)).toBe('55%')
    expect(kept.told).toEqual([])
    fireEvent.pointerUp(line, { pointerId: 1 })
    expect(kept.told).toEqual([55])
    expect(line).toHaveAttribute('aria-valuenow', '55')
  })

  it('leaves the column its 20 rem, and the big charts enough to be read', () => {
    const line = show()
    drag(line, 95)
    fireEvent.pointerUp(line, { pointerId: 1 })
    drag(line, 5)
    fireEvent.pointerUp(line, { pointerId: 1 })
    expect(kept.told).toEqual([80, 27.75])
  })

  it('moves by the keys, to both ends, and goes back to 65 to 35', async () => {
    const line = show()
    line.focus()
    await userEvent.keyboard('{ArrowLeft}{ArrowLeft}{ArrowRight}{End}{Home}{Enter}')
    expect(kept.told).toEqual([64, 63, 64, 80, 27.75, 65])
    await userEvent.keyboard('{ArrowLeft}')
    await userEvent.dblClick(line)
    expect(kept.told.slice(-2)).toEqual([64, 65])
  })

  it('starts a key from where the line really stands, when the window is too narrow for 65 to 35', async () => {
    const line = show(55 * REM)
    line.focus()
    await userEvent.keyboard('{ArrowLeft}')
    expect(kept.told[0]).toBe(62.64)
  })

  it('has a place at every width that has two sides', () => {
    for (const width of [47.75, 60, 90, 160]) {
      const share = heldShare(65, width)
      expect(((100 - share) / 100) * width).toBeGreaterThanOrEqual(19.99)
      expect((share / 100) * width).toBeGreaterThanOrEqual(26.99)
    }
  })
})

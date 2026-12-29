import { screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { NOT_TESTED } from '../../../src/whatif/words'
import { THE_OFFER, start, visit, LINK, begun } from './desk'

vi.mock('../../../src/whatif/WhatIfChart', () => import('../../whatif/StandInChart'))

const REFUSED = 'The browser did not allow full screen'

beforeEach(() => localStorage.clear())

function fullScreen(asked: () => Promise<void>) {
  Object.defineProperty(document, 'fullscreenEnabled', { configurable: true, value: true })
  Object.defineProperty(HTMLElement.prototype, 'requestFullscreen', { configurable: true, value: asked })
}

afterEach(() => {
  Reflect.deleteProperty(document, 'fullscreenEnabled')
  Reflect.deleteProperty(HTMLElement.prototype, 'requestFullscreen')
})

describe('What if in full screen', () => {
  it('takes the whole page, the question of another day with it', async () => {
    const asked = vi.fn(() => Promise.resolve())
    fullScreen(asked)
    await start()
    await userEvent.click(screen.getByRole('button', { name: 'Full screen' }))
    expect(asked.mock.contexts).toEqual([screen.getByRole('region', { name: 'What if' })])
    expect(screen.queryByText(REFUSED)).not.toBeInTheDocument()
  })

  it('says so when the browser refuses it', async () => {
    fullScreen(vi.fn(() => Promise.reject(new TypeError('not granted'))))
    await start()
    await userEvent.click(screen.getByRole('button', { name: 'Full screen' }))
    expect(await screen.findByText(REFUSED)).toBeVisible()
  })

  it('is not offered where the browser has none', async () => {
    await start()
    expect(screen.queryByRole('button', { name: 'Full screen' })).not.toBeInTheDocument()
  })
})

describe('the status line above the charts', () => {
  it('says once, in plain sight, that no unseen day has judged the paths, with the whole sentence as its title', async () => {
    await start()
    expect(screen.getByText('Tried on open days, not yet on unseen ones')).toHaveAttribute('title', NOT_TESTED)
  })

  it('says nothing of it once the paths are trusted', async () => {
    await begun(visit(LINK, {}, { ...THE_OFFER, marks: { ...THE_OFFER.marks, paths: true } }))
    expect(screen.queryByText('Tried on open days, not yet on unseen ones')).not.toBeInTheDocument()
  })

  it.each([
    [{ paths: false, prices: null }, 'The paths have not passed their test'],
    [{ paths: false, prices: false }, 'The paths have not passed their test'],
    [{ paths: true, prices: false }, "The options' prices have not passed their test"],
  ])('says in its place that a test was not passed: %o', async (failed, words) => {
    await begun(visit(LINK, {}, { ...THE_OFFER, marks: { ...THE_OFFER.marks, ...failed } }))
    expect(screen.getByText(words)).toHaveAttribute('title', 'The tab Basis lists what has been tested.')
    expect(screen.queryByText('Tried on open days, not yet on unseen ones')).not.toBeInTheDocument()
  })
})

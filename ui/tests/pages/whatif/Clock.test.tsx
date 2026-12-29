import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { changes } from '../admin/serve'
import { start, stateAt } from './desk'

vi.mock('../../../src/whatif/WhatIfChart', () => import('../../whatif/StandInChart'))

beforeEach(() => localStorage.clear())

describe('the clock of a past day', () => {
  it('has the speeds as a row of buttons, as on the Replay page, with the one in force pressed', async () => {
    const { sent, say } = await start()
    const speeds = within(screen.getByRole('group', { name: 'Speed' })).getAllByRole('button')
    const pressed = () => speeds.filter((each) => each.getAttribute('aria-pressed') === 'true').map((each) => each.textContent)
    expect(speeds.map((each) => each.textContent)).toEqual(['1x', '2x', '5x', '10x', '30x', '60x'])
    expect(screen.queryByRole('combobox', { name: 'Speed' })).not.toBeInTheDocument()
    await say(stateAt(0))
    expect(pressed()).toEqual(['1x'])
    await userEvent.click(speeds[4])
    expect(changes(sent).at(-1)).toMatchObject({ path: '/api/v1/replays/r1/control', body: { action: 'speed', speed: 30 } })
    await say(stateAt(0, {}, { speed: 30 }))
    expect(pressed()).toEqual(['30x'])
  })
})

import { act, render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { useState } from 'react'
import { describe, expect, it, vi } from 'vitest'
import { dropKept, forgetKept, readKept, signingOut, useKept, whenForgotten, whenSigningOut, writeKept } from '../../../src/pages/shell/kept'

function Counter({ name }: { name: string }) {
  const [count, setCount] = useKept(`counter:${name}`, 0)
  return (
    <button type="button" onClick={() => setCount((before) => before + 1)}>
      {`${name} ${count}`}
    </button>
  )
}

function Shown() {
  const [on, setOn] = useState(true)
  return (
    <>
      <button type="button" onClick={() => setOn(!on)}>
        toggle
      </button>
      {on && <Counter name="a" />}
      <Counter name="b" />
    </>
  )
}

describe('kept state', () => {
  it('outlives the component that holds it, each key on its own', async () => {
    render(<Shown />)
    await userEvent.click(screen.getByRole('button', { name: 'a 0' }))
    await userEvent.click(screen.getByRole('button', { name: 'a 1' }))
    await userEvent.click(screen.getByRole('button', { name: 'toggle' }))
    expect(screen.queryByRole('button', { name: /^a / })).not.toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'toggle' }))
    expect(screen.getByRole('button', { name: 'a 2' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'b 0' })).toBeInTheDocument()
  })

  it('is forgotten as a whole, with what registered to be told, and shown fresh after', async () => {
    const told = vi.fn()
    const quiet = whenForgotten(told)
    render(<Counter name="c" />)
    await userEvent.click(screen.getByRole('button', { name: 'c 0' }))
    act(() => forgetKept())
    expect(told).toHaveBeenCalledOnce()
    expect(readKept('counter:c')).toBe(0)
    expect(screen.getByRole('button', { name: 'c 0' })).toBeInTheDocument()
    quiet()
  })

  it('drops one place and what lies under it, and nothing that only shares its first letters', () => {
    for (const key of ['runs:new:s1:1', 'runs:new:s1:1:form', 'runs:new:s1:1:dte', 'runs:new:s1:10:form', 'runs:new:s2:1:form']) {
      writeKept(key, key)
    }
    dropKept('runs:new:s1:1')
    expect(['runs:new:s1:1', 'runs:new:s1:1:form', 'runs:new:s1:1:dte'].map((key) => readKept(key))).toEqual([undefined, undefined, undefined])
    expect(readKept('runs:new:s1:10:form')).toBe('runs:new:s1:10:form')
    expect(readKept('runs:new:s2:1:form')).toBe('runs:new:s2:1:form')
  })

  it('tells what registered for a sign-out with the token, and goes on when one fails', async () => {
    const closed = vi.fn(async () => undefined)
    const broken = vi.fn(async () => {
      throw new Error('gone')
    })
    const quiet = [whenSigningOut(closed), whenSigningOut(broken)]
    await signingOut('the-csrf')
    expect(closed).toHaveBeenCalledWith('the-csrf')
    expect(broken).toHaveBeenCalledWith('the-csrf')
    quiet.forEach((each) => each())
  })
})

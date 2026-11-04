import { fireEvent, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { useState } from 'react'
import { describe, expect, it } from 'vitest'
import { ExpressionField } from '../../src/builder/ExpressionField'
import { changes, json, me, renderWithClient, serve } from '../pages/admin/serve'

function Host() {
  const [expression, setExpression] = useState('')
  const [other, setOther] = useState('first')
  return (
    <>
      <ExpressionField label="Expression" value={expression} onChange={setExpression} spec={{ other }} path="/entry" />
      <button type="button" onClick={() => setOther('second')}>
        Change another field
      </button>
    </>
  )
}

describe('the expression check', () => {
  it('validates the document as it stands when the pause ends, not as it stood at the keystroke', async () => {
    const sent = serve({
      'GET /api/v1/auth/me': me(),
      'POST /api/v1/strategies/validate': json({ valid: true, warnings: [] }),
    })
    renderWithClient(<Host />)
    fireEvent.change(screen.getByLabelText('Expression'), { target: { value: 'close > 1' } })
    await userEvent.click(screen.getByRole('button', { name: 'Change another field' }))
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({ spec: { other: 'second' } })
  })
})

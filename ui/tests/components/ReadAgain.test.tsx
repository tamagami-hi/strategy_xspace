import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { ReadAgain } from '../../src/components/ReadAgain'

const FAILED = new Error('the service is unavailable')

describe('ReadAgain', () => {
  it('says in one line that a re-read failed, while the data last read stays shown', () => {
    render(<ReadAgain what="The run" query={{ isError: true, error: FAILED, data: { name: 'shown' } }} />)
    expect(screen.getByRole('status')).toHaveTextContent(
      'The run could not be read again (the service is unavailable); this is as it was last read.',
    )
  })

  it('says nothing while the reads succeed', () => {
    const { container } = render(<ReadAgain what="The run" query={{ isError: false, error: null, data: { name: 'shown' } }} />)
    expect(container).toBeEmptyDOMElement()
  })

  it('leaves a failed first read, with nothing shown, to the page error', () => {
    const { container } = render(<ReadAgain what="The run" query={{ isError: true, error: FAILED, data: undefined }} />)
    expect(container).toBeEmptyDOMElement()
  })
})

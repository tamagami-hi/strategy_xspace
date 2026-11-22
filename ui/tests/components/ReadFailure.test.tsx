import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { ReadFailure, failedFirst } from '../../src/components/ReadFailure'

const FAILED = new Error('the service is unavailable')
const AGAIN = 'The runs could not be read again (the service is unavailable); this is as it was last read.'

describe('ReadFailure', () => {
  it('names what could not be read when nothing was shown before', () => {
    render(<ReadFailure what="The runs" query={{ isError: true, error: FAILED, data: undefined }} />)
    expect(screen.getByRole('alert')).toHaveTextContent('The runs could not be read: the service is unavailable')
    expect(screen.queryByRole('status')).not.toBeInTheDocument()
  })

  it('keeps to a one-line notice when a re-read fails under the data last read', () => {
    render(<ReadFailure what="The runs" query={{ isError: true, error: FAILED, data: [] }} />)
    expect(screen.getByRole('status')).toHaveTextContent(AGAIN)
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })

  it('treats data held over from another read as nothing read, and says the read failed', () => {
    render(<ReadFailure what="The trades" query={{ isError: true, error: FAILED, data: [], isPlaceholderData: true }} />)
    expect(screen.getByRole('alert')).toHaveTextContent('The trades could not be read: the service is unavailable')
    expect(screen.queryByRole('status')).not.toBeInTheDocument()
  })

  it("shows a first failure the page's own way when it asks", () => {
    render(
      <ReadFailure
        what="The breakdown"
        query={{ isError: true, error: FAILED, data: undefined }}
        alone={(error) => <p role="alert">{`refused: ${error.message}`}</p>}
      />,
    )
    expect(screen.getByRole('alert')).toHaveTextContent('refused: the service is unavailable')
  })

  it('says nothing while the reads succeed', () => {
    const { container } = render(<ReadFailure what="The runs" query={{ isError: false, error: null, data: [] }} />)
    expect(container).toBeEmptyDOMElement()
  })

  it('tells a page to hold back only what never arrived', () => {
    expect(failedFirst({ isError: true, error: FAILED, data: undefined })).toBe(true)
    expect(failedFirst({ isError: true, error: FAILED, data: [], isPlaceholderData: true })).toBe(true)
    expect(failedFirst({ isError: true, error: FAILED, data: [] })).toBe(false)
    expect(failedFirst({ isError: false, error: null, data: undefined })).toBe(false)
  })
})

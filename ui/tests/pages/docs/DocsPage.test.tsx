import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { COPIED_FOR_MS } from '../../../src/pages/docs/CopyAll'
import { manualsText } from '../../../src/pages/docs/clipboard'
import { MANUAL_IDS, MANUAL_NAMES, MANUALS } from '../../../src/pages/docs/manuals'
import { json } from '../admin/serve'
import { renderAt, signedIn, signedOut } from '../../support/routed'

const TITLES = [
  'Getting started with StrategySpace',
  'Writing a strategy: the document',
  'The expression language',
  'Parameters, sweeps and telling a real edge from a lucky one',
  'Trading a day by hand: the option simulator',
  'What if: the ways the rest of a day could go',
  'Connect Claude',
]
const WORKED_EXAMPLE = 'sweeps-worked-example-from-a-sweep-to-a-hold-out'
const AS_A_VISITOR = { 'GET /api/v1/auth/me': signedOut, 'GET /api/v1/auth/identity': json({ access_email: null }) }

const scrolled = vi.fn()

function reducedMotion(reduced: boolean) {
  vi.stubGlobal('matchMedia', (query: string) => ({ matches: reduced && query.includes('reduce'), media: query }))
}

beforeEach(() => {
  scrolled.mockReset()
  Object.defineProperty(Element.prototype, 'scrollIntoView', { configurable: true, value: scrolled })
})

afterEach(() => {
  Reflect.deleteProperty(Element.prototype, 'scrollIntoView')
  Reflect.deleteProperty(document, 'execCommand')
})

function scrolledTo() {
  return scrolled.mock.contexts.map((element) => (element as Element).id)
}

async function contents() {
  return screen.findByRole('navigation', { name: 'Contents' })
}

describe('the docs page', () => {
  it('says under its title how many manuals it holds, and names each of them', async () => {
    renderAt('/docs', AS_A_VISITOR)
    await screen.findByRole('heading', { level: 1, name: 'Docs' })
    const line = screen.getByText(new RegExp(`^${manualsText(MANUAL_IDS.length)}: `, 'i'))
    expect(new Set(MANUAL_NAMES).size).toBe(MANUAL_IDS.length)
    expect(line).toHaveTextContent(MANUAL_NAMES.join(', ').replace(/, ([^,]*)$/, ' and $1'))
    expect(line).toHaveTextContent(/^[A-Z]/)
  })

  it('opens for a visitor with no app session, outside the shell, and says where to sign in', async () => {
    renderAt('/docs', AS_A_VISITOR)
    expect(await screen.findByRole('heading', { level: 1, name: 'Docs' })).toBeInTheDocument()
    expect(screen.queryByRole('navigation', { name: 'Pages' })).not.toBeInTheDocument()
    const line = screen.getByText(/reading without signing in/)
    expect(within(line).getByRole('link', { name: 'Sign in' })).toHaveAttribute('href', '/login')
    expect(line).toHaveTextContent('to build and run strategies')
    expect(screen.getAllByRole('heading', { level: 2 }).map((heading) => heading.textContent)).toEqual(TITLES)
  })

  it('opens inside the shell for a signed-in user, its menu entry marked and no visitor line', async () => {
    renderAt('/docs', { 'GET /api/v1/auth/me': signedIn('user') })
    const nav = await screen.findByRole('navigation', { name: 'Pages' })
    await waitFor(() => expect(within(nav).getByRole('link', { name: 'Docs' })).toHaveAttribute('aria-current', 'page'))
    expect(within(screen.getByRole('banner')).getByRole('heading', { level: 1, name: 'Docs' })).toBeInTheDocument()
    expect(screen.queryByText(/reading without signing in/)).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Copy all' })).toBeInTheDocument()
  })

  it('lists the seven manuals in its contents, each with its sections', async () => {
    renderAt('/docs', AS_A_VISITOR)
    const nav = await contents()
    const manuals = within(nav).getAllByRole('listitem').filter((item) => item.parentElement?.parentElement === nav)
    expect(manuals.map((item) => item.querySelector('a')?.textContent)).toEqual(TITLES)
    const sweeps = within(manuals[3]).getAllByRole('link').map((link) => [link.textContent, link.getAttribute('href')])
    expect(sweeps[0]).toEqual([TITLES[3], '#sweeps'])
    expect(sweeps).toContainEqual(['Worked example: from a sweep to a hold-out', `#${WORKED_EXAMPLE}`])
    expect(sweeps).toHaveLength(10)
  })

  it('jumps to a section from the contents, smoothly, focusing it and staying on /docs', async () => {
    reducedMotion(false)
    const { router } = renderAt('/docs', AS_A_VISITOR)
    await userEvent.click(within(await contents()).getByRole('link', { name: 'Worked example: from a sweep to a hold-out' }))
    expect(scrolledTo()).toEqual([WORKED_EXAMPLE])
    expect(scrolled).toHaveBeenCalledWith({ behavior: 'smooth', block: 'start' })
    expect(document.activeElement?.id).toBe(WORKED_EXAMPLE)
    await waitFor(() => expect(router.state.location.hash).toBe(WORKED_EXAMPLE))
    expect(router.state.location.pathname).toBe('/docs')
  })

  it('jumps at once for a reader who prefers reduced motion', async () => {
    reducedMotion(true)
    renderAt('/docs', AS_A_VISITOR)
    await userEvent.click(within(await contents()).getByRole('link', { name: 'Run settings' }))
    expect(scrolled).toHaveBeenCalledWith({ behavior: 'auto', block: 'start' })
  })

  it('follows a link between manuals within the page', async () => {
    reducedMotion(false)
    const { router, view } = renderAt('/docs', AS_A_VISITOR)
    await contents()
    const link = view.container.querySelector<HTMLAnchorElement>('#sweeps ~ * a[href="#strategies-run-settings"]')
    expect(link).not.toBeNull()
    await userEvent.click(link as HTMLAnchorElement)
    expect(scrolledTo()).toEqual(['strategies-run-settings'])
    expect(document.activeElement?.id).toBe('strategies-run-settings')
    expect(router.state.location.pathname).toBe('/docs')
  })

  it('lands a deep link on its heading', async () => {
    renderAt(`/docs#${WORKED_EXAMPLE}`, AS_A_VISITOR)
    await contents()
    await waitFor(() => expect(document.activeElement?.id).toBe(WORKED_EXAMPLE))
    expect(scrolledTo()).toContain(WORKED_EXAMPLE)
  })

  it('copies the seven manuals whole and says so, then labels the button Copy all again', async () => {
    const user = userEvent.setup()
    const writeText = vi.fn(async () => undefined)
    Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText } })
    renderAt('/docs', AS_A_VISITOR)
    const button = await screen.findByRole('button', { name: 'Copy all' })
    await user.click(button)
    const copied = String(writeText.mock.calls.at(0)?.at(0))
    for (const manual of MANUALS) {
      expect(copied).toContain(manual.source.trim())
    }
    const status = screen.getByRole('status')
    expect(status).toHaveAttribute('aria-live', 'polite')
    expect(status).toHaveTextContent(`Copied all seven manuals, ${[...copied].length.toLocaleString('en-IN')} characters`)
    expect(button).toHaveTextContent('Copied')
    await waitFor(() => expect(button).toHaveTextContent('Copy all'), { timeout: COPIED_FOR_MS + 2_000 })
  })

  it('puts a fresh message in the status region on every copy, so a second copy is announced too', async () => {
    const user = userEvent.setup()
    const writeText = vi.fn(async () => undefined)
    Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText } })
    renderAt('/docs', AS_A_VISITOR)
    const button = await screen.findByRole('button', { name: 'Copy all' })
    await user.click(button)
    const status = screen.getByRole('status')
    const first = status.firstElementChild
    expect(first).toHaveTextContent(/Copied all seven manuals/)
    await user.click(button)
    await waitFor(() => expect(status.firstElementChild).not.toBe(first))
    expect(status.firstElementChild).toHaveTextContent(/Copied all seven manuals/)
  })

  it('says the browser refused, and what to do, when neither way of copying works', async () => {
    const user = userEvent.setup()
    Object.defineProperty(navigator, 'clipboard', { configurable: true, value: undefined })
    Object.defineProperty(document, 'execCommand', { configurable: true, value: () => false })
    renderAt('/docs', AS_A_VISITOR)
    const button = await screen.findByRole('button', { name: 'Copy all' })
    await user.click(button)
    expect(screen.getByRole('status')).toHaveTextContent(/refused.*select/i)
    expect(button).toHaveTextContent('Copy all')
  })

  it('is reached from the sign-in page without signing in', async () => {
    const { router } = renderAt('/login', AS_A_VISITOR)
    await userEvent.click(await screen.findByRole('link', { name: 'Read the docs' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/docs'))
    expect(await screen.findByRole('heading', { level: 1, name: 'Docs' })).toBeInTheDocument()
  })
})

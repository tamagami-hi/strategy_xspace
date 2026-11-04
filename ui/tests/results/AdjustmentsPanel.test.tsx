import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { ComponentProps } from 'react'
import { describe, expect, it, vi } from 'vitest'
import type { Settings } from '../../src/api/types'
import { AdjustmentsPanel } from '../../src/results/AdjustmentsPanel'
import { settingsText } from '../../src/results/panelState'
import { type Route, changes, json, me, renderWithClient, serve } from '../pages/admin/serve'
import { DAY, metrics } from './fixtures'

const ADJUSTMENTS = '/api/v1/runs/r1/adjustments'
const DAILY = '/api/v1/runs/r1/daily?adjustment=base'
const CATALOGUE = '/api/v1/market/underlyings'
const NONE: Settings = {
  slippage_pct_ppb: null,
  slippage_scope: 'every_fill',
  vix: null,
  dte: null,
  weekdays: null,
  excluded_dates: null,
  regimes: null,
}
const SETTINGS: Settings = { ...NONE, slippage_pct_ppb: 15000000 }
const APPLIED = { adjustment_id: 'a1', settings: SETTINGS, metrics: { ...metrics(-1041001, 7), family_trials: 2 }, trial_recorded: true }
const ROW = { adjustment_id: 'a1', settings: SETTINGS, created_ts: 0, created_by: 'ann', metrics: APPLIED.metrics, analysis_status: 'queued' }
const LISTED = json({ current_adjustment_id: 'a1', items: [ROW] })
const EMPTY = json({ current_adjustment_id: null, items: [] })

type Props = Partial<ComponentProps<typeof AdjustmentsPanel>>

function routes(extra: Record<string, Route> = {}) {
  return serve({
    'GET /api/v1/auth/me': me(),
    [`GET ${ADJUSTMENTS}`]: EMPTY,
    'GET /api/v1/runs/r1/daily?adjustment=base': json({ view: 'base', days: [] }),
    ...extra,
  })
}

function panel(props: Props = {}) {
  const onView = vi.fn()
  renderWithClient(
    <AdjustmentsPanel
      run="r1"
      view="base"
      onView={onView}
      readOnly={false}
      base={NONE}
      strategyType="intraday"
      trials={{ count: 1, exact: false }}
      {...props}
    />,
  )
  return onView
}

function posted(sent: ReturnType<typeof serve>) {
  return changes(sent).map((each) => each.body)
}

async function apply() {
  await userEvent.click(screen.getByRole('button', { name: 'Apply' }))
}

describe('the adjustments panel', () => {
  it("posts data-model §2's settings in full", async () => {
    const catalogue = {
      as_of_ts: 0,
      range: null,
      include_untrusted_days: false,
      underlyings: [
        { name: 'NIFTY', kind: 'index', instruments: [{ instrument: 'options' }] },
        { name: 'BANKNIFTY', kind: 'index', instruments: [{ instrument: 'options' }] },
        { name: 'INDIAVIX', kind: 'index', instruments: [{ instrument: 'spot' }] },
        { name: 'RELIANCE', kind: 'stock', instruments: [{ instrument: 'options' }] },
      ],
    }
    const labelled = { ...DAY, regime_labels: { vix_bucket: 'low', trend: 'up', gap: 'up' } }
    const sent = routes({
      [`POST ${ADJUSTMENTS}`]: json(APPLIED, 201),
      [`GET ${CATALOGUE}`]: json(catalogue),
      [`GET ${DAILY}`]: json({ view: 'base', days: [labelled, { ...labelled, regime_labels: { vix_bucket: 'mid' } }] }),
    })
    const onView = panel()
    await userEvent.type(screen.getByLabelText('Slippage %'), '1.5')
    await userEvent.selectOptions(screen.getByLabelText('Slippage on'), 'exit_only')
    await userEvent.selectOptions(screen.getByLabelText('VIX rule'), 'above')
    await userEvent.type(screen.getByLabelText('India VIX'), '14')
    await userEvent.selectOptions(screen.getByLabelText('VIX at'), 'day_open')
    const from = screen.getByLabelText('VIX from')
    await within(from).findByRole('option', { name: 'BANKNIFTY' })
    expect(within(from).getAllByRole('option').map((option) => option.textContent)).toEqual(["NIFTY's chain", 'BANKNIFTY'])
    await userEvent.selectOptions(from, 'BANKNIFTY')
    const dte = screen.getByRole('group', { name: 'Keep DTE' })
    await userEvent.click(within(dte).getByLabelText('6'))
    await userEvent.click(within(dte).getByLabelText('5'))
    await userEvent.type(screen.getByLabelText('Custom DTE'), '9, 7')
    await userEvent.click(within(screen.getByRole('group', { name: 'Keep weekdays' })).getByLabelText('fri'))
    await userEvent.type(screen.getByLabelText('Excluded dates'), '2026-08-15, 2026-08-27')
    const bucket = await screen.findByRole('group', { name: 'Regime vix_bucket' })
    await userEvent.click(within(bucket).getByLabelText('mid'))
    await userEvent.click(within(bucket).getByLabelText('low'))
    expect(screen.queryByRole('group', { name: 'Regime gap' })).not.toBeInTheDocument()
    await apply()
    await waitFor(() => expect(onView).toHaveBeenCalledWith('a1'))
    expect(changes(sent)).toEqual([
      {
        method: 'POST',
        path: ADJUSTMENTS,
        csrf: 'the-csrf',
        body: {
          settings: {
            slippage_pct: '1.5',
            slippage_scope: 'exit_only',
            vix: { op: 'above', value_x100: 1400, at: 'day_open', origin: 'BANKNIFTY' },
            dte: [0, 1, 2, 3, 4, 7, 9],
            weekdays: ['mon', 'tue', 'wed', 'thu'],
            excluded_dates: ['2026-08-15', '2026-08-27'],
            regimes: { vix_bucket: ['low', 'mid'] },
          },
        },
      },
    ])
    expect(screen.getByText("Recorded one more trial of the strategy's family: 2 trials")).toBeInTheDocument()
  })

  it('leaves out what is not set, reads VIX from NIFTY unless told, and says when settings were applied before', async () => {
    const sent = routes({ [`POST ${ADJUSTMENTS}`]: json({ ...APPLIED, trial_recorded: false }) })
    panel({ base: null })
    await apply()
    expect(
      await screen.findByText('These settings were applied before: no trial is recorded, and the view switches to them'),
    ).toBeInTheDocument()
    expect(posted(sent)).toEqual([
      { settings: { slippage_scope: 'every_fill', vix: null, dte: null, weekdays: null, excluded_dates: null, regimes: null } },
    ])
  })

  it('offers "expiry day only" and "0–6" as shortcuts', async () => {
    const sent = routes({ [`POST ${ADJUSTMENTS}`]: json(APPLIED, 201) })
    panel()
    await userEvent.type(screen.getByLabelText('Custom DTE'), '9')
    await userEvent.click(screen.getByRole('button', { name: 'Expiry day only' }))
    const dte = screen.getByRole('group', { name: 'Keep DTE' })
    expect(within(dte).getByLabelText('0')).toBeChecked()
    expect(within(dte).getByLabelText('1')).not.toBeChecked()
    expect(screen.getByLabelText('Custom DTE')).toHaveValue('')
    await apply()
    await waitFor(() => expect(posted(sent)).toHaveLength(1))
    expect(posted(sent)[0]).toMatchObject({ settings: { dte: [0] } })
    await userEvent.click(screen.getByRole('button', { name: '0–6' }))
    expect(within(screen.getByRole('group', { name: 'Keep DTE' })).getByLabelText('6')).toBeChecked()
  })

  it('refuses what cannot be a setting before sending, and shows a refusal', async () => {
    const sent = routes({ [`POST ${ADJUSTMENTS}`]: json({ error: { code: 'conflict', message: 'the run is not done' } }, 409) })
    panel()
    await userEvent.selectOptions(screen.getByLabelText('VIX rule'), 'below')
    await userEvent.type(screen.getByLabelText('India VIX'), 'high')
    await apply()
    expect(await screen.findByRole('alert')).toHaveTextContent('Type India VIX as a number')
    await userEvent.clear(screen.getByLabelText('India VIX'))
    await userEvent.type(screen.getByLabelText('India VIX'), '18.25')
    await userEvent.type(screen.getByLabelText('Custom DTE'), 'soon')
    await apply()
    await waitFor(() => expect(screen.getByRole('alert')).toHaveTextContent('Type custom DTE values as whole days'))
    await userEvent.clear(screen.getByLabelText('Custom DTE'))
    await userEvent.type(screen.getByLabelText('Excluded dates'), '15 August')
    await apply()
    await waitFor(() => expect(screen.getByRole('alert')).toHaveTextContent('Type excluded dates as YYYY-MM-DD'))
    expect(changes(sent)).toEqual([])
    await userEvent.clear(screen.getByLabelText('Excluded dates'))
    await apply()
    await waitFor(() => expect(screen.getByRole('alert')).toHaveTextContent('the run is not done'))
  })

  it("says before applying that this records a new trial, and the family's count after it", async () => {
    routes()
    panel({ trials: { count: 4, exact: true } })
    await userEvent.type(screen.getByLabelText('Slippage %'), '1')
    expect(screen.getByText("This records a new trial of the strategy's family: 5 trials after it")).toBeInTheDocument()
  })

  it('says one trial and one trade in the singular', async () => {
    const one = { ...metrics(-1041001, 1), family_trials: 1 }
    routes({
      [`GET ${ADJUSTMENTS}`]: json({ current_adjustment_id: 'a1', items: [{ ...ROW, metrics: one }] }),
      [`POST ${ADJUSTMENTS}`]: json({ ...APPLIED, metrics: one }, 201),
    })
    panel({ trials: { count: 0, exact: true } })
    expect(await screen.findByText('net -₹10,410.01, 1 trade')).toBeInTheDocument()
    await userEvent.type(screen.getByLabelText('Slippage %'), '1')
    expect(screen.getByText("This records a new trial of the strategy's family: 1 trial after it")).toBeInTheDocument()
    await apply()
    expect(await screen.findByText("Recorded one more trial of the strategy's family: 1 trial")).toBeInTheDocument()
  })

  it('says the least it knows of the count when no answer has given it', async () => {
    routes()
    panel({ trials: { count: 2, exact: false } })
    await userEvent.type(screen.getByLabelText('Slippage %'), '1')
    expect(screen.getByText("This records a new trial of the strategy's family: at least 3 trials after it")).toBeInTheDocument()
  })

  it('records nothing for settings the run already has, and switches to them', async () => {
    const sent = routes({ [`GET ${ADJUSTMENTS}`]: LISTED, [`POST ${ADJUSTMENTS}`]: json({ ...APPLIED, trial_recorded: false }) })
    const onView = panel()
    await screen.findByRole('button', { name: 'slippage 1.5%; no VIX rule; every DTE; every weekday' })
    await userEvent.type(screen.getByLabelText('Slippage %'), '1.50')
    expect(screen.getByText('These settings are already on this run: applying records nothing and switches to them')).toBeInTheDocument()
    await apply()
    await waitFor(() => expect(onView).toHaveBeenCalledWith('a1'))
    expect(posted(sent)).toHaveLength(1)
  })

  it("waits for an adjustment's settings before offering the controls", async () => {
    routes()
    panel({ view: 'a1' })
    expect(await screen.findByText('Reading the settings…')).toBeInTheDocument()
    expect(screen.queryByLabelText('Slippage %')).not.toBeInTheDocument()
  })

  it("switches to the base view without recording, when the panel holds the base view's settings", async () => {
    const base = { ...NONE, slippage_pct_ppb: 5000000 }
    const sent = routes({ [`GET ${ADJUSTMENTS}`]: LISTED })
    const onView = panel({ view: 'a1', base })
    const slippage = await screen.findByLabelText('Slippage %')
    await userEvent.clear(slippage)
    await userEvent.type(slippage, '0.5')
    expect(screen.getByText('These settings are already on this run: applying records nothing and switches to them')).toBeInTheDocument()
    await apply()
    expect(onView).toHaveBeenCalledWith('base')
    expect(changes(sent)).toEqual([])
  })

  it("reads a base view that lists DTE 0–6 and every weekday as the panel's own: nothing changed records nothing", async () => {
    const sent = routes()
    const onView = panel({ base: { ...NONE, dte: [0, 1, 2, 3, 4, 5, 6], weekdays: ['mon', 'tue', 'wed', 'thu', 'fri'] } })
    expect(screen.getByText('These settings are already on this run: applying records nothing and switches to them')).toBeInTheDocument()
    await apply()
    expect(onView).toHaveBeenCalledWith('base')
    expect(changes(sent)).toEqual([])
  })

  it("starts from the view shown: the base view's filters, or an adjustment's settings", async () => {
    routes({
      [`GET ${ADJUSTMENTS}`]: json({
        current_adjustment_id: 'a2',
        items: [
          {
            ...ROW,
            adjustment_id: 'a2',
            settings: {
              ...NONE,
              slippage_pct_ppb: 2500000,
              slippage_scope: 'entry_only',
              vix: { op: 'below', value_x100: 1825, at: 'day_open', origin: 'SENSEX' },
              dte: [0, 2, 9],
              weekdays: ['mon'],
              excluded_dates: ['2026-08-15'],
              regimes: { trend: ['up'] },
            },
          },
        ],
      }),
    })
    panel({ view: 'a2' })
    expect(await screen.findByLabelText('Slippage %')).toHaveValue('0.25')
    expect(screen.getByLabelText('Slippage on')).toHaveValue('entry_only')
    expect(screen.getByLabelText('VIX rule')).toHaveValue('below')
    expect(screen.getByLabelText('India VIX')).toHaveValue('18.25')
    expect(screen.getByLabelText('VIX at')).toHaveValue('day_open')
    expect(screen.getByLabelText('VIX from')).toHaveValue('SENSEX')
    const dte = screen.getByRole('group', { name: 'Keep DTE' })
    expect(within(dte).getByLabelText('2')).toBeChecked()
    expect(within(dte).getByLabelText('1')).not.toBeChecked()
    expect(screen.getByLabelText('Custom DTE')).toHaveValue('9')
    expect(within(screen.getByRole('group', { name: 'Keep weekdays' })).getByLabelText('tue')).not.toBeChecked()
    expect(screen.getByLabelText('Excluded dates')).toHaveValue('2026-08-15')
  })

  it('offers no regime when the days carry no labels, and says so', async () => {
    routes({ [`GET ${DAILY}`]: json({ view: 'base', days: [DAY] }) })
    panel()
    expect(await screen.findByText("No regime labels in this run's days")).toBeInTheDocument()
  })

  it.each([
    ['btst', 'A BTST strategy'],
    ['positional', 'A positional strategy'],
  ])('offers only slippage for a %s strategy, with the reason, and posts only its keys', async (kind, named) => {
    const sent = routes({ [`POST ${ADJUSTMENTS}`]: json(APPLIED, 201) })
    panel({ strategyType: kind })
    expect(screen.getByText(`${named} ran its filters inside the test, so only slippage is adjusted here: changing them is a new version and a new run.`)).toBeInTheDocument()
    expect(screen.queryByLabelText('VIX rule')).not.toBeInTheDocument()
    expect(screen.queryByRole('group', { name: 'Keep DTE' })).not.toBeInTheDocument()
    expect(screen.queryByRole('group', { name: 'Keep weekdays' })).not.toBeInTheDocument()
    expect(screen.queryByLabelText('Excluded dates')).not.toBeInTheDocument()
    await userEvent.type(screen.getByLabelText('Slippage %'), '0.5')
    await userEvent.selectOptions(screen.getByLabelText('Slippage on'), 'entry_only')
    await apply()
    await waitFor(() => expect(posted(sent)).toEqual([{ settings: { slippage_pct: '0.5', slippage_scope: 'entry_only' } }]))
  })

  it('offers only slippage until the strategy is read', () => {
    routes()
    panel({ strategyType: null })
    expect(screen.getByLabelText('Slippage %')).toBeInTheDocument()
    expect(screen.queryByLabelText('VIX rule')).not.toBeInTheDocument()
    expect(screen.getByText('Reading the strategy: only slippage is offered until then.')).toBeInTheDocument()
  })

  it("lists the run's adjustments with their headline numbers to switch between, read-only for a grantee", async () => {
    routes({ [`GET ${ADJUSTMENTS}`]: LISTED })
    const onView = panel({ readOnly: true })
    const item = await screen.findByRole('button', { name: 'slippage 1.5%; no VIX rule; every DTE; every weekday' })
    expect(screen.getByText('net -₹10,410.01, 7 trades')).toBeInTheDocument()
    expect(screen.getByText('win rate 69.2%, drawdown ₹10,408.47, analysis queued')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Apply' })).not.toBeInTheDocument()
    expect(screen.queryByLabelText('Slippage %')).not.toBeInTheDocument()
    await userEvent.click(item)
    expect(onView).toHaveBeenCalledWith('a1')
    await userEvent.click(screen.getByRole('button', { name: 'Base view' }))
    expect(onView).toHaveBeenLastCalledWith('base')
  })

  it('names every setting of an adjustment', () => {
    expect(settingsText({ ...NONE, vix: { op: 'below', value_x100: 1825, at: 'entry' }, dte: [0], weekdays: ['thu'] })).toBe(
      'slippage unset; VIX below 18.25; DTE 0; thu',
    )
    expect(
      settingsText({
        ...NONE,
        slippage_pct_ppb: 5000000,
        slippage_scope: 'exit_only',
        vix: { op: 'above', value_x100: 1500, at: 'day_open', origin: 'BANKNIFTY' },
        excluded_dates: ['2026-08-15', '2026-08-27'],
        regimes: { vix_bucket: ['low', 'mid'] },
      }),
    ).toBe(
      "slippage 0.5% on exits only; VIX above 15.00 at the day's open from BANKNIFTY; every DTE; every weekday; " +
        '2 dates excluded; vix_bucket low, mid',
    )
  })
})

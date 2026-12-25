import { signedInAsAdmin } from './support'
import { type Item, LONG, SEVEN_FIGURE_PAISE, WIDTH_TEST_MS, WINDOW, type WidthView, heldSteady, legsHeldSteady, part, tab, widest } from './columnWidths'
import { test } from './steadyMade'

test.describe.configure({ mode: 'serial', timeout: WIDTH_TEST_MS })

test.afterEach(async ({ page }) => {
  await page.unrouteAll({ behavior: 'ignoreErrors' })
})

const NANO_PER_PAISA = 1_000_000_000n
const WIDE_NANO = String(BigInt(SEVEN_FIGURE_PAISE) * NANO_PER_PAISA)
const A_LONG_PARAMETER = '2026-11-03'
const DAY_MS = 86_400_000

function keyedAt(base: Item, key: string, at: number) {
  return typeof base[key] === 'number' ? at + 1 : `${String(base[key])}-${at}`
}

function dayAfter(date: unknown, at: number) {
  return new Date(Date.parse(String(date)) + at * DAY_MS).toISOString().slice(0, 10)
}

function bestOf(base: Item) {
  const best = base.best_trial as { metrics: Record<string, Item> } | null
  const objective = String(base.objective)
  return best && { ...best, metrics: { ...best.metrics, [objective]: { ...best.metrics[objective], value: SEVEN_FIGURE_PAISE } } }
}

function legsOf(base: Item, at: number, wide: boolean) {
  const legs = base.legs as Item[]
  return legs.map((leg, place) => ({
    ...leg,
    trade_id: at * legs.length + place + 1,
    net_pnl_nano_paise: wide ? WIDE_NANO : leg.net_pnl_nano_paise,
    gross_pnl_paise: wide ? SEVEN_FIGURE_PAISE : leg.gross_pnl_paise,
    spread_slippage_paise: wide ? -SEVEN_FIGURE_PAISE : leg.spread_slippage_paise,
    mae_paise: wide ? SEVEN_FIGURE_PAISE : leg.mae_paise,
    mfe_paise: wide ? -SEVEN_FIGURE_PAISE : leg.mfe_paise,
  }))
}

const LEG_FIGURES = ['Net', 'Gross', 'Measured slippage', 'MAE', 'MFE']
const TRADES: WidthView = {
  name: 'Trades',
  table: 'Trades',
  served: /\/api\/v1\/runs\/[^/]+\/positions\?/,
  base: (items) => items[0],
  row: (base, at, again) => {
    const wide = widest(at, again)
    return {
      ...base,
      position: keyedAt(base, 'position', at),
      entry_ts: Number(base.entry_ts) + at * 1_000,
      net_pnl_nano_paise: wide ? WIDE_NANO : base.net_pnl_nano_paise,
      gross_pnl_paise: wide ? SEVEN_FIGURE_PAISE : base.gross_pnl_paise,
      spread_slippage_paise: wide ? -SEVEN_FIGURE_PAISE : base.spread_slippage_paise,
      legs: legsOf(base, at, wide),
    }
  },
  open: (page, made) => part(page, made.run, 'Trades'),
  refetch: 'focus',
  newestFirst: false,
  figures: ['Net profit', 'Before charges', 'Slippage met'],
}

const VIEWS: readonly WidthView[] = [
  TRADES,
  {
    name: 'Days',
    table: 'Days',
    served: /\/api\/v1\/runs\/[^/]+\/daily\?/,
    field: 'days',
    base: (days) => days[0],
    row: (base, at, again) => {
      const wide = widest(at, again)
      return {
        ...base,
        date: dayAfter(base.date, at),
        status: 'traded',
        net_pnl_paise: wide ? SEVEN_FIGURE_PAISE : base.net_pnl_paise,
        gross_pnl_paise: wide ? SEVEN_FIGURE_PAISE : base.gross_pnl_paise,
        max_open_profit_paise: wide ? -SEVEN_FIGURE_PAISE : base.max_open_profit_paise,
        max_open_loss_paise: wide ? SEVEN_FIGURE_PAISE : base.max_open_loss_paise,
      }
    },
    open: (page, made) => part(page, made.run, 'Days'),
    refetch: 'focus',
    newestFirst: false,
    figures: ['Net', 'Gross', 'Max open profit', 'Max open loss'],
  },
  {
    name: 'Trials',
    table: 'Trials',
    served: /\/api\/v1\/sweeps\/[^/]+\/trials\?/,
    base: (items) => items[0],
    row: (base, at, again) => {
      const parameters = base.parameters as Item
      const wide = widest(at, again)
      return {
        ...base,
        trial_index: at,
        parameters: Object.fromEntries(Object.keys(parameters).map((name) => [name, wide ? A_LONG_PARAMETER : parameters[name]])),
      }
    },
    open: (page, made) => tab(page, made.sweep, 'Summary'),
    refetch: 'focus',
    newestFirst: false,
    figures: ['sl_pct'],
  },
  {
    name: 'Sweeps',
    table: 'Sweeps',
    served: /\/api\/v1\/sweeps\?limit=/,
    base: (items) => items[0],
    row: (base, at, again) => {
      const wide = widest(at, again)
      const fields = base.run_fields as Item | null
      return {
        ...base,
        id: keyedAt(base, 'id', at),
        run_fields: wide && fields ? { ...fields, name: LONG } : fields,
        best_trial: wide ? bestOf(base) : base.best_trial,
      }
    },
    open: (page) => page.goto('/sweeps'),
    refetch: 'focus',
    newestFirst: true,
    figures: ['Best trial'],
  },
]

test("no column of Trades, Days, a sweep's Trials or Sweeps moves, and no seven-figure value is cut, as the table is scrolled, read again and drawn in each theme", async ({
  page,
  made,
}) => {
  await page.setViewportSize(WINDOW)
  await signedInAsAdmin(page)
  for (const view of VIEWS) {
    await heldSteady(page, made, view)
  }
})

test("no column of a trade's legs moves, and no seven-figure value is cut, as they are read again and drawn in each theme", async ({
  page,
  made,
}) => {
  await page.setViewportSize(WINDOW)
  await signedInAsAdmin(page)
  await legsHeldSteady(page, made, TRADES, LEG_FIGURES)
})

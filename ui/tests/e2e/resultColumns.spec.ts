import { signedInAsAdmin } from './support'
import { type Item, LONG, SEVEN_FIGURE_PAISE, WIDTH_TEST_MS, WINDOW, type WidthView, heldSteady, tab, widest } from './columnWidths'
import { test } from './steadyMade'

test.describe.configure({ mode: 'serial', timeout: WIDTH_TEST_MS })

test.afterEach(async ({ page }) => {
  await page.unrouteAll({ behavior: 'ignoreErrors' })
})

const NANO_PER_PAISA = 1_000_000_000n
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

const VIEWS: readonly WidthView[] = [
  {
    name: 'Trades',
    table: 'Trades',
    served: /\/api\/v1\/runs\/[^/]+\/trades\?/,
    base: (items) => items[0],
    row: (base, at, again) => {
      const wide = widest(at, again)
      return {
        ...base,
        trade_id: keyedAt(base, 'trade_id', at),
        net_pnl_nano_paise: wide ? String(BigInt(SEVEN_FIGURE_PAISE) * NANO_PER_PAISA) : base.net_pnl_nano_paise,
        gross_pnl_paise: wide ? SEVEN_FIGURE_PAISE : base.gross_pnl_paise,
        spread_slippage_paise: wide ? -SEVEN_FIGURE_PAISE : base.spread_slippage_paise,
        mae_paise: wide ? SEVEN_FIGURE_PAISE : base.mae_paise,
        mfe_paise: wide ? -SEVEN_FIGURE_PAISE : base.mfe_paise,
      }
    },
    open: (page, made) => tab(page, made.run, 'Trades'),
    refetch: 'focus',
    newestFirst: false,
    figures: ['Net', 'Gross', 'Measured slippage', 'MAE', 'MFE'],
  },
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
    open: (page, made) => tab(page, made.run, 'Days'),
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

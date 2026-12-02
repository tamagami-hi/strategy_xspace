import { type Locator, type Page, expect, test } from '@playwright/test'
import { closeTheSessionToday, fromTheMenu, signedInAsAdmin } from './support'

const NAME = 'the spike put and its call'
const SPIKE = 'spike("atm_iv", param("w"), 20, 5m).up >= param("k")'
const PUT = `${SPIKE} and spot < ago(spot, 15m) and straddle("atm") > straddle_vwap("atm")`
const CALL = `${SPIKE} and spot > ago(spot, 2m) and straddle("atm") > straddle_vwap("atm")`
const LADDER =
  'straddle("atm") crosses_above first_known(ema(straddle("atm"), 5340), ema(straddle("atm"), 3300), ema(straddle("atm"), 2040), ' +
  'ema(straddle("atm"), 1260), ema(straddle("atm"), 780), ema(straddle("atm"), 480))'
const SIDES = [
  { expr: PUT, open: ['pe_short', 'leg_3'], cap: '1' },
  { expr: CALL, open: ['ce_short', 'leg_4'], cap: '1' },
] as const

function side(page: Page, number: number) {
  return page.getByRole('group', { name: `Side ${number}`, exact: true })
}

async function parameter(page: Page, number: number, name: string, value: string) {
  await page.getByRole('button', { name: 'Add a parameter' }).click()
  const declared = page.getByRole('group', { name: `Parameter ${number}` })
  await declared.getByLabel('Parameter name').fill(name)
  await declared.getByLabel('Value', { exact: true }).fill(value)
}

async function leg(page: Page, number: number, action: 'sell' | 'buy', option: 'CE' | 'PE', otm: boolean) {
  const row = page.getByRole('group', { name: `Leg ${number}`, exact: true })
  await row.getByRole('combobox', { name: 'Action', exact: true }).selectOption(action)
  await row.getByRole('combobox', { name: 'Option', exact: true }).selectOption(option)
  if (otm) {
    await row.getByRole('combobox', { name: 'Strike', exact: true }).selectOption('OTM')
    await row.getByLabel('Strikes away', { exact: true }).fill('4')
  }
  await row.getByRole('button', { name: 'Stops, targets and re-entry' }).click()
  await row.getByRole('combobox', { name: 'Stop-loss', exact: true }).selectOption('none')
}

async function legs(page: Page) {
  const section = page.getByRole('group', { name: 'Legs', exact: true })
  await section.getByRole('button', { name: 'Add a leg', exact: true }).click()
  await section.getByRole('button', { name: 'Add a leg', exact: true }).click()
  await leg(page, 1, 'sell', 'CE', false)
  await leg(page, 2, 'sell', 'PE', false)
  await leg(page, 3, 'buy', 'PE', true)
  await leg(page, 4, 'buy', 'CE', true)
}

async function sides(page: Page, entry: Locator) {
  await entry.getByRole('radio', { name: 'Sides, each its own expression' }).check()
  await entry.getByRole('radio', { name: 'Each side its own book' }).check()
  for (const [index, each] of SIDES.entries()) {
    const number = index + 1
    await side(page, number).getByRole('textbox', { name: `Side ${number} expression`, exact: true }).fill(each.expr)
    for (const id of each.open) {
      await side(page, number).getByRole('group', { name: `Side ${number} opens` }).getByLabel(id).check()
    }
    await side(page, number).getByRole('textbox', { name: `Side ${number} entries a day, at most`, exact: true }).fill(each.cap)
  }
  await side(page, 1).getByRole('button', { name: 'Add an exit condition to side 1', exact: true }).click()
  await side(page, 1).getByRole('textbox', { name: 'Side 1 exit condition 1', exact: true }).fill(LADDER)
  await entry.getByRole('textbox', { name: 'Entries a day, at most', exact: true }).fill('2')
}

async function risk(page: Page) {
  const timing = page.getByRole('group', { name: 'Timing' })
  await timing.getByLabel('To', { exact: true }).fill('15:00:00')
  await timing.getByLabel('Exit time', { exact: true }).fill('15:10:00')
  const exits = page.getByRole('group', { name: 'Exits and risk', exact: true })
  await exits.getByRole('combobox', { name: 'Overall stop-loss in', exact: true }).selectOption('premium_pct')
  await exits.getByRole('textbox', { name: 'Overall stop-loss, % of combined premium', exact: true }).fill('50')
}

async function expectEverySide(page: Page) {
  const entry = page.getByRole('group', { name: 'Entry', exact: true })
  await expect(entry.getByRole('radio', { name: 'Each side its own book' })).toBeChecked()
  for (const [index, each] of SIDES.entries()) {
    const number = index + 1
    await expect(side(page, number).getByRole('textbox', { name: `Side ${number} expression`, exact: true })).toHaveValue(each.expr)
    for (const id of each.open) {
      await expect(side(page, number).getByRole('group', { name: `Side ${number} opens` }).getByLabel(id)).toBeChecked()
    }
    await expect(side(page, number).getByRole('textbox', { name: `Side ${number} entries a day, at most`, exact: true })).toHaveValue(each.cap)
  }
  await expect(side(page, 1).getByRole('textbox', { name: 'Side 1 exit condition 1', exact: true })).toHaveValue(LADDER)
  await expect(side(page, 2).getByRole('textbox', { name: 'Side 2 exit condition 1', exact: true })).toHaveCount(0)
  await expect(entry.getByRole('textbox', { name: 'Entries a day, at most', exact: true })).toHaveValue('2')
}

test('the spike put and its call, each side its own book, saves, reloads and keeps every field', async ({ page }) => {
  test.setTimeout(150_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await fromTheMenu(page, 'New strategy')
  await expect(page.getByRole('radio', { name: 'NIFTY' })).toBeEnabled()
  await page.getByRole('radio', { name: 'NIFTY' }).check()
  await page.getByLabel('Name', { exact: true }).fill(NAME)
  await page.getByLabel('Slippage, % of premium').fill('0.5')
  await parameter(page, 1, 'w', '5m')
  await parameter(page, 2, 'k', '2')
  await legs(page)
  const entry = page.getByRole('group', { name: 'Entry', exact: true })
  await sides(page, entry)
  await risk(page)

  const summary = page.getByRole('complementary', { name: 'Summary' })
  await summary.getByRole('button', { name: 'Validate' }).click()
  await expect(page.getByText('The document is valid.')).toBeVisible()
  await expect(page.getByText(/Each side keeps its own book: .* Side 1 enters at most once a day and closes its legs when straddle/)).toBeVisible()
  await page.getByRole('button', { name: 'Save as version 1' }).click()
  await expect(page.getByRole('heading', { name: `Run ${NAME}, version 1` })).toBeVisible()

  await page.reload()
  await fromTheMenu(page, 'Strategies')
  await page.getByRole('link', { name: NAME }).first().click()
  await page.getByRole('tab', { name: 'Definition' }).click()
  await expect(page.getByText(/Side 2 enters at most once a day\./)).toBeVisible()
  await page.getByRole('button', { name: 'Edit as version 2' }).click()
  await expectEverySide(page)
})

import { expect, test } from '@playwright/test'
import { closeTheSessionToday, signedInAsAdmin } from './support'

const DAY = '2026-10-28'
const STEPS = 4

test('a stop and a target set on a placed leg exit it once the replay plays on', async ({ page }) => {
  test.setTimeout(120_000)
  await signedInAsAdmin(page)
  await closeTheSessionToday(page)
  await page.setViewportSize({ width: 1280, height: 800 })
  await page.goto(`/simulator?date=${DAY}&underlying=NIFTY`)
  await page.getByRole('button', { name: 'Open the day' }).click()
  await expect(page.getByRole('tablist', { name: 'The book' })).toBeVisible()
  const clock = page.getByRole('timer', { name: 'Replay clock' })
  await page.getByRole('button', { name: 'On 15 minutes' }).click()
  await expect(clock).not.toHaveText(/^09:15:00/)
  const atm = page.getByRole('table', { name: 'Option chain' }).locator('tr[data-atm="true"]')
  await atm.getByRole('button', { name: /^Sell .* CE$/ }).click()
  await page.getByRole('tab', { name: 'Legs' }).click()
  await page.getByRole('button', { name: 'Settings of leg 1' }).click()
  const form = page.getByRole('form', { name: 'Rules of leg 1' })
  await form.getByRole('combobox', { name: 'Stop in' }).selectOption({ label: '% of premium' })
  await form.getByRole('textbox', { name: 'Stop', exact: true }).fill('0.01')
  await form.getByRole('combobox', { name: 'Target in' }).selectOption({ label: '% of premium' })
  await form.getByRole('textbox', { name: 'Target', exact: true }).fill('0.01')
  await form.getByRole('button', { name: 'Save' }).click()
  await expect(page.getByLabel('State of leg 1')).toContainText('Stop at premium')
  for (let step = 0; step < STEPS; step += 1) {
    const at = await clock.innerText()
    await page.getByRole('button', { name: 'On 15 minutes' }).click()
    await expect(clock).not.toHaveText(at)
  }
  await expect(page.getByRole('list', { name: 'Rule exits and re-entries of leg 1' })).toContainText(/leg 1 exited by its (stop|target)/)
  await page.getByRole('tab', { name: 'Positions' }).click()
  await expect(page.getByRole('table', { name: 'Legs' }).getByText('Closed')).toHaveCount(1)
})

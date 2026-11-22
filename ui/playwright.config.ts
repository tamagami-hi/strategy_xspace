import { defineConfig, devices } from '@playwright/test'
import { fileURLToPath } from 'node:url'
const repository = fileURLToPath(new URL('..', import.meta.url))
const port = Number(process.env.SSP_E2E_PORT ?? 31450)
const address = (offset: number) => `127.0.0.1:${port + offset}`
if (!process.env.SSP_TEST_DATABASE_URL) {
  throw new Error(
    'SSP_TEST_DATABASE_URL is unset: the end-to-end run makes its own database on the test Postgres of README.md, Getting started',
  )
}
export default defineConfig({
  testDir: 'tests/e2e',
  forbidOnly: !!process.env.CI,
  workers: 1,
  use: {
    baseURL: `http://${address(0)}`,
  },
  projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'] } }],
  webServer: {
    command: 'sh tests/e2e/serve.sh',
    url: `http://${address(1)}/health`,
    reuseExistingServer: false,
    gracefulShutdown: { signal: 'SIGTERM', timeout: 15_000 },
    env: {
      SSP_HTTP_ADDR: address(0),
      SSP_SECOND_HTTP_ADDR: address(1),
      SSP_SECOND_ACCESS_EMAIL: 'e2e@strategyspace.test',
      SSP_HOME: repository,
      SSP_ARCHIVE_DIR: `${repository}tests/fixtures/examples`,
      SSP_LOT_MASTER_URL: `http://${address(2)}/api-scrip-master-detailed.csv`,
      SSP_REQUIRE_ACCESS: 'false',
      SSP_DEV_ACCESS_EMAIL: 'e2e@strategyspace.test',
      SSP_ADMIN_USERNAME: 'e2e-admin',
      SSP_ADMIN_PASSWORD: 'the end-to-end admin password',
      SSP_LOG: 'info',
    },
  },
})

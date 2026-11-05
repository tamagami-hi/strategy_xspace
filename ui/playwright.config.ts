import { defineConfig, devices } from '@playwright/test'
import { fileURLToPath } from 'node:url'
const repository = fileURLToPath(new URL('..', import.meta.url))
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
    baseURL: 'http://127.0.0.1:31450',
  },
  projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'] } }],
  webServer: {
    command: 'sh tests/e2e/serve.sh',
    url: 'http://127.0.0.1:31451/health',
    reuseExistingServer: false,
    gracefulShutdown: { signal: 'SIGTERM', timeout: 15_000 },
    env: {
      SSP_HTTP_ADDR: '127.0.0.1:31450',
      SSP_SECOND_HTTP_ADDR: '127.0.0.1:31451',
      SSP_SECOND_ACCESS_EMAIL: 'second@strategyspace.test',
      SSP_HOME: repository,
      SSP_ARCHIVE_DIR: `${repository}tests/fixtures/examples`,
      SSP_LOT_MASTER_URL: 'http://127.0.0.1:31452/api-scrip-master-detailed.csv',
      SSP_REQUIRE_ACCESS: 'false',
      SSP_DEV_ACCESS_EMAIL: 'e2e@strategyspace.test',
      SSP_ADMIN_USERNAME: 'e2e-admin',
      SSP_ADMIN_PASSWORD: 'the end-to-end admin password',
      SSP_ADMIN_EMAIL: 'e2e@strategyspace.test',
      SSP_LOG: 'info',
    },
  },
})

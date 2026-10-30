import { defineConfig, devices } from '@playwright/test'
import { fileURLToPath } from 'node:url'

const repository = fileURLToPath(new URL('..', import.meta.url))
const databaseUrl = process.env.SSP_DATABASE_URL
if (!databaseUrl) {
  throw new Error(
    'SSP_DATABASE_URL is unset: the end-to-end run needs the test Postgres of README.md, Getting started',
  )
}

export default defineConfig({
  testDir: 'tests/e2e',
  forbidOnly: !!process.env.CI,
  use: {
    baseURL: 'http://127.0.0.1:47450',
  },
  projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'] } }],
  webServer: {
    command: '../target/debug/ssp-app',
    url: 'http://127.0.0.1:47450/health',
    reuseExistingServer: false,
    env: {
      SSP_HTTP_ADDR: '127.0.0.1:47450',
      SSP_HOME: repository,
      SSP_ARCHIVE_DIR: `${repository}tests/fixtures/archive`,
      SSP_APP_DATA_DIR: `${repository}target/e2e-data`,
      SSP_DATABASE_URL: databaseUrl,
      SSP_REQUIRE_ACCESS: 'false',
      SSP_DEV_ACCESS_EMAIL: 'e2e@strategyspace.test',
      SSP_ADMIN_USERNAME: 'e2e-admin',
      SSP_ADMIN_PASSWORD: 'the end-to-end admin password',
      SSP_ADMIN_EMAIL: 'e2e@strategyspace.test',
      SSP_LOG: 'info',
    },
  },
})

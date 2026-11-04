import react from '@vitejs/plugin-react'
import { configDefaults, defineConfig } from 'vitest/config'

const app = 'http://127.0.0.1:47450'

export default defineConfig({
  plugins: [react()],
  server: {
    proxy: {
      '/api': app,
      '/health': app,
    },
  },
  test: {
    environment: 'jsdom',
    include: ['tests/**/*.test.{ts,tsx}'],
    exclude: [...configDefaults.exclude, 'tests/e2e/**'],
    setupFiles: ['tests/setup.ts'],
    testTimeout: 30_000,
    coverage: {
      provider: 'v8',
      include: ['src/**/*.{ts,tsx}'],
      exclude: ['src/main.tsx'],
      thresholds: {
        lines: 80,
        branches: 80,
        functions: 80,
        statements: 80,
      },
    },
  },
})

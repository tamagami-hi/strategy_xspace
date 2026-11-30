import { fileURLToPath } from 'node:url'
import react from '@vitejs/plugin-react'
import { searchForWorkspaceRoot } from 'vite'
import { configDefaults, defineConfig } from 'vitest/config'

const app = 'http://127.0.0.1:47450'
const PLOTLY_CHUNK = /^plotly/
const EVERY_FUNCTION_RUNS_ON_LOAD = '//# allFunctionsCalledOnLoad'
const MANUALS = fileURLToPath(new URL('../docs/manual', import.meta.url))

export default defineConfig({
  plugins: [react()],
  resolve: {
    alias: { '@manual': MANUALS },
  },
  build: {
    rolldownOptions: {
      output: {
        postBanner: (chunk) => (PLOTLY_CHUNK.test(chunk.name) ? EVERY_FUNCTION_RUNS_ON_LOAD : ''),
      },
    },
  },
  server: {
    fs: {
      allow: [searchForWorkspaceRoot(process.cwd()), MANUALS],
    },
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

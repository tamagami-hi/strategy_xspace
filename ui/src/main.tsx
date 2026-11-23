import { QueryClientProvider } from '@tanstack/react-query'
import { RouterProvider } from '@tanstack/react-router'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { appQueryClient } from './api/queryClient'
import { applyStoredTheme } from './pages/shell/ThemeSwitch'
import { createAppRouter } from './router'
import './styles/fonts.css'
import './styles/tokens.css'
import './styles/base.css'

const root = document.getElementById('root')
if (!root) {
  throw new Error('index.html has no #root element')
}

applyStoredTheme()

const queryClient = appQueryClient()
const router = createAppRouter()

createRoot(root).render(
  <StrictMode>
    <QueryClientProvider client={queryClient}>
      <RouterProvider router={router} />
    </QueryClientProvider>
  </StrictMode>,
)

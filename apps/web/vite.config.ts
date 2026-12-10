/// <reference types="vitest/config" />
import { existsSync } from 'node:fs'

import tailwindcss from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// The api server (apps/api). `cargo dev` runs it on :8080; override with
// API_ORIGIN if you run it elsewhere (e.g. a non-default PORT in apps/api/.env).
const apiOrigin = process.env.API_ORIGIN ?? 'http://localhost:8080'

// Dev proxy, only when the project has an api (a static-site-only project
// removes apps/api with `generators remove-api`). Local builds leave
// VITE_API_BASE_URL unset, so the app calls `/api` same-origin and this proxy
// forwards it; on Render the app calls the api service's URL directly.
const hasApi = existsSync(new URL('../api/Cargo.toml', import.meta.url))
const proxy = hasApi
  ? {
      '/api': apiOrigin,
      '/health': apiOrigin,
    }
  : undefined

// https://vite.dev/config/
export default defineConfig({
  plugins: [react(), tailwindcss()],
  server: { port: 5173, strictPort: true, proxy },
  preview: { port: 4173, strictPort: true, proxy },
  test: {
    environment: 'jsdom',
    setupFiles: ['./src/test/setup.ts'],
  },
})

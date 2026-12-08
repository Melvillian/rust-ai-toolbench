/// <reference types="vitest/config" />
import tailwindcss from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// The api server (apps/api). `cargo dev` runs it on :8080; override with
// API_ORIGIN if you run it elsewhere (e.g. a non-default PORT in apps/api/.env).
const apiOrigin = process.env.API_ORIGIN ?? 'http://localhost:8080'

// Dev proxy: the local stand-in for the Render static site's `/api/*` rewrite
// (and `cargo preview`'s proxy), so the app always fetches by relative path.
const proxy = {
  '/api': apiOrigin,
  '/health': apiOrigin,
}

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

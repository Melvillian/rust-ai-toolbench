// Build-time env vars this app reads (Vite only exposes `VITE_`-prefixed ones).
interface ImportMetaEnv {
  /** The api's public URL on Render; unset locally (same-origin `/api`). */
  readonly VITE_API_BASE_URL?: string
}

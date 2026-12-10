/** Shape of `GET /api/hello` (see `apps/api/src/app.rs`). */
export interface HelloResponse {
  message: string
}

/** Path of the greeting endpoint on the api. */
export const HELLO_URL = '/api/hello'

/**
 * The api's origin, baked in at build time. On Render it is the api service's
 * public URL (render.yaml sets `VITE_API_BASE_URL` from the api's
 * `RENDER_EXTERNAL_URL`), so the browser calls the api cross-origin and the
 * api allows this site via CORS. Unset (local dev, `cargo preview`) → empty,
 * i.e. same-origin `/api/...` through the Vite / preview proxy.
 */
export const API_BASE_URL: string = import.meta.env.VITE_API_BASE_URL ?? ''

/** Full URL for an api `path` such as {@link HELLO_URL}. */
export function apiUrl(path: string, base: string = API_BASE_URL): string {
  return `${base.replace(/\/+$/, '')}${path}`
}

export async function fetchHello(signal?: AbortSignal): Promise<string> {
  const response = await fetch(apiUrl(HELLO_URL), { signal })
  if (!response.ok) {
    throw new Error(`HTTP ${response.status}`)
  }
  const body = (await response.json()) as HelloResponse
  return body.message
}

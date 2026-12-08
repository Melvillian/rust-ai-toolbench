/** Shape of `GET /api/hello` (see `apps/api/src/app.rs`). */
export interface HelloResponse {
  message: string
}

/**
 * Fetch by relative path so the Vite dev proxy, `cargo preview`, and the
 * static site's prod `/api/*` rewrite all work unchanged.
 */
export const HELLO_URL = '/api/hello'

export async function fetchHello(signal?: AbortSignal): Promise<string> {
  const response = await fetch(HELLO_URL, { signal })
  if (!response.ok) {
    throw new Error(`HTTP ${response.status}`)
  }
  const body = (await response.json()) as HelloResponse
  return body.message
}

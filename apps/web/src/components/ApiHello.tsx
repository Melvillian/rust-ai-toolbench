// The web → api demo: fetches `GET /api/hello` and shows the result. It is
// the only part of the web app that needs apps/api; `generators remove-api`
// deletes it (with src/api/hello.ts) when the project is a static site only.
import { useEffect, useState } from 'react'

import { HELLO_URL, fetchHello } from '../api/hello'

type ApiState =
  | { status: 'loading' }
  | { status: 'ok'; message: string }
  | { status: 'error'; detail: string }

export function ApiHello() {
  const [api, setApi] = useState<ApiState>({ status: 'loading' })

  useEffect(() => {
    const controller = new AbortController()
    fetchHello(controller.signal)
      .then((message) => setApi({ status: 'ok', message }))
      .catch((error: unknown) => {
        if (controller.signal.aborted) return
        setApi({ status: 'error', detail: String(error) })
      })
    return () => controller.abort()
  }, [])

  return (
    <>
      <p className="mb-2">
        This starter page calls <code>GET {HELLO_URL}</code> on the axum server
        to prove the web → api wiring:
      </p>
      {api.status === 'loading' && <p className="text-gray-500">Loading…</p>}
      {api.status === 'ok' && (
        <p className="rounded border border-green-200 bg-green-50 p-3">
          API says: <strong>{api.message}</strong>
        </p>
      )}
      {api.status === 'error' && (
        <p role="alert" className="rounded border border-red-200 bg-red-50 p-3">
          API call failed ({api.detail}). In dev, make sure the api server is
          running: <code>cargo dev</code> starts both processes.
        </p>
      )}
    </>
  )
}

import { render, screen } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'

import { HELLO_URL, apiUrl } from '../api/hello'
import { ApiHello } from './ApiHello'

describe('ApiHello', () => {
  it('shows a loading state while the request is pending', () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(() => new Promise(() => {})),
    )
    render(<ApiHello />)
    expect(screen.getByText('Loading…')).toBeInTheDocument()
  })

  it('shows the api message on success', async () => {
    const fetchMock = vi.fn<typeof fetch>(async () =>
      Response.json({ message: 'Hello from the api endpoint!' }),
    )
    vi.stubGlobal('fetch', fetchMock)
    render(<ApiHello />)
    expect(
      await screen.findByText('Hello from the api endpoint!'),
    ).toBeInTheDocument()
    expect(fetchMock).toHaveBeenCalledWith(apiUrl(HELLO_URL), expect.anything())
  })

  it('shows an error when the api responds with a failure', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => new Response('nope', { status: 502 })),
    )
    render(<ApiHello />)
    expect(await screen.findByRole('alert')).toHaveTextContent('HTTP 502')
  })
})

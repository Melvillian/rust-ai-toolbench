import { render, screen } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'

import { Home } from './Home'

describe('Home', () => {
  it('renders the heading', () => {
    // The api demo (if present) fetches on mount; keep that request pending.
    vi.stubGlobal(
      'fetch',
      vi.fn(() => new Promise(() => {})),
    )
    render(<Home />)
    expect(screen.getByRole('heading', { name: 'Home' })).toBeInTheDocument()
  })
})

import { screen } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'

import { renderAt } from './test/renderAt'

describe('App', () => {
  it('renders the nav and the routed page', () => {
    renderAt('/about')
    expect(screen.getByRole('link', { name: 'Home' })).toHaveAttribute(
      'href',
      '/',
    )
    expect(screen.getByRole('link', { name: 'About' })).toHaveAttribute(
      'href',
      '/about',
    )
    expect(
      screen.getByRole('heading', { name: 'About this template' }),
    ).toBeInTheDocument()
  })

  it('renders the home page at /', () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(() => new Promise(() => {})),
    )
    renderAt('/')
    expect(screen.getByRole('heading', { name: 'Home' })).toBeInTheDocument()
    expect(screen.getByText(/\/api\/hello/)).toBeInTheDocument()
  })
})

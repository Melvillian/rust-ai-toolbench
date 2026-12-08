import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'

import { About } from './About'

describe('About', () => {
  it('renders the heading and instructions', () => {
    render(<About />)
    expect(
      screen.getByRole('heading', { name: 'About this template' }),
    ).toBeInTheDocument()
    expect(screen.getByText('src/routes.tsx')).toBeInTheDocument()
  })
})

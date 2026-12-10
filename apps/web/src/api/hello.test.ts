import { describe, expect, it } from 'vitest'

import { HELLO_URL, apiUrl } from './hello'

describe('apiUrl', () => {
  it('stays same-origin without a base URL', () => {
    expect(apiUrl(HELLO_URL, '')).toBe('/api/hello')
  })

  it('prefixes the base URL, dropping trailing slashes', () => {
    expect(apiUrl(HELLO_URL, 'https://repo-api.onrender.com')).toBe(
      'https://repo-api.onrender.com/api/hello',
    )
    expect(apiUrl(HELLO_URL, 'https://repo-api.onrender.com/')).toBe(
      'https://repo-api.onrender.com/api/hello',
    )
  })
})

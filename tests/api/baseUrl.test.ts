import { describe, it, expect, afterEach, vi } from 'vitest'
import { apiBaseUrl } from '../../src/api/baseUrl.js'

afterEach(() => vi.unstubAllEnvs())

describe('apiBaseUrl', () => {
  it.each([undefined, ''])('defaults to Bitbucket Cloud when the override is %j', (value) => {
    vi.stubEnv('BITBUCKET_API_URL', value)
    expect(apiBaseUrl()).toBe('https://api.bitbucket.org/2.0')
  })

  it('accepts a loopback address', () => {
    vi.stubEnv('BITBUCKET_API_URL', 'http://127.0.0.1:8080/2.0')
    expect(apiBaseUrl()).toBe('http://127.0.0.1:8080/2.0')
  })

  it.each([
    'https://evil.example/2.0',
    'http://127.0.0.1:80@evil.example/2.0',
    'http://127.0.0.1.evil.example:80/2.0',
    'http://127.0.0.1/2.0',
  ])('rejects %s so the token never leaves the machine', (value) => {
    vi.stubEnv('BITBUCKET_API_URL', value)
    expect(() => apiBaseUrl()).toThrow('BITBUCKET_API_URL must look like http://127.0.0.1:<port>/<path>.')
  })
})

const BITBUCKET_CLOUD_URL = 'https://api.bitbucket.org/2.0'
const LOOPBACK_URL = /^http:\/\/127\.0\.0\.1:\d+(?:\/[\w./-]*)?$/

export function apiBaseUrl(): string {
  const override = process.env.BITBUCKET_API_URL
  if (!override) return BITBUCKET_CLOUD_URL
  if (!LOOPBACK_URL.test(override)) {
    throw new Error('BITBUCKET_API_URL must look like http://127.0.0.1:<port>/<path>.')
  }
  return override
}

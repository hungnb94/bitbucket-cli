import axios, { type AxiosError } from 'axios'
import { apiBaseUrl } from '../api/baseUrl.js'

export type UserInfo = {
  username: string
  displayName: string
  accountId: string
}

type BitbucketUserResponse = {
  username: string
  display_name: string
  account_id: string
}

export function buildBasicAuth(email: string, apiToken: string): string {
  return 'Basic ' + Buffer.from(`${email}:${apiToken}`).toString('base64')
}

async function fetchUser(email: string, apiToken: string): Promise<BitbucketUserResponse> {
  const response = await axios.get<BitbucketUserResponse>(
    `${apiBaseUrl()}/user`,
    {
      headers: { Authorization: buildBasicAuth(email, apiToken) },
      timeout: 10000,
    }
  )
  return response.data
}

function toUserInfo(data: BitbucketUserResponse): UserInfo {
  return {
    username: data.username,
    displayName: data.display_name,
    accountId: data.account_id,
  }
}

function throwFriendlyAxiosError(error: AxiosError, afterRetry = false): never {
  if (error.response?.status === 401) throw new Error('401 Unauthorized')
  if (error.response?.status === 403) {
    throw new Error('403 Forbidden: token missing required scopes, check your token scopes')
  }
  if (error.response) {
    throw new Error(`Request failed with status ${error.response.status}`)
  }
  const suffix = afterRetry ? ' after retry' : ''
  throw new Error(`Connection failed${suffix}. Check your network connection.`)
}

export async function validateCredentials(creds: {
  email: string
  apiToken: string
}): Promise<UserInfo> {
  try {
    return toUserInfo(await fetchUser(creds.email, creds.apiToken))
  } catch (error) {
    if (!axios.isAxiosError(error)) throw error

    if (error.code === 'ECONNABORTED' || error.code === 'ETIMEDOUT') {
      try {
        return toUserInfo(await fetchUser(creds.email, creds.apiToken))
      } catch (retryError) {
        if (!axios.isAxiosError(retryError)) throw retryError
        throwFriendlyAxiosError(retryError, true)
      }
    }

    throwFriendlyAxiosError(error)
  }
}

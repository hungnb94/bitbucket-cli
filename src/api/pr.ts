import axios from 'axios'
import type { PullRequest, DiffStat } from '../pr/types.js'
import type { UpdatePatch } from '../pr/update.js'
import { buildClient, withRetry } from './client.js'
import { toReviewerPayload } from './reviewers.js'
import type { ReviewerRef } from '../pr/reviewers.js'

type BitbucketPRResponse = {
  id: number
  title: string
  author: { display_name: string; uuid?: string; account_id?: string }
  state: string
  updated_on: string
  description: string
  reviewers: Array<{ display_name: string; uuid: string; account_id?: string }>
  participants?: Array<{ user: { display_name: string }; approved: boolean }>
  source: { branch: { name: string } }
  destination: { branch: { name: string } }
  close_source_branch: boolean
}

type BitbucketDiffstatEntry = {
  lines_added: number
  lines_removed: number
}

function toPullRequest(data: BitbucketPRResponse): PullRequest {
  return {
    id: data.id,
    title: data.title,
    authorName: data.author.display_name,
    authorUuid: data.author.uuid,
    authorAccountId: data.author.account_id,
    state: data.state as PullRequest['state'],
    updatedOn: data.updated_on,
    description: data.description ?? '',
    reviewerNames: (data.reviewers ?? []).map((r) => r.display_name),
    reviewerUuids: (data.reviewers ?? []).map((r) => r.uuid),
    reviewerAccountIds: (data.reviewers ?? []).map((r) => r.account_id),
    approvedByNames: data.participants?.filter((p) => p.approved).map((p) => p.user.display_name),
    closeSourceBranch: data.close_source_branch ?? false,
    sourceBranch: data.source.branch.name,
    destBranch: data.destination.branch.name,
  }
}

export async function listPullRequests(
  workspace: string,
  repo: string,
  state: string,
  limit: number
): Promise<PullRequest[]> {
  return withRetry(async () => {
    const client = buildClient()
    const params: Record<string, string | number> =
      state === 'all'
        ? { pagelen: limit, q: 'state IN ("OPEN", "MERGED", "DECLINED", "SUPERSEDED")' }
        : { pagelen: limit, state: state.toUpperCase() }
    const response = await client.get<{ values: BitbucketPRResponse[] }>(
      `/repositories/${workspace}/${repo}/pullrequests`,
      { params }
    )
    return response.data.values.map(toPullRequest)
  })
}

export async function getPullRequest(
  workspace: string,
  repo: string,
  id: number
): Promise<PullRequest> {
  return withRetry(async () => {
    const client = buildClient()
    const response = await client.get<BitbucketPRResponse>(
      `/repositories/${workspace}/${repo}/pullrequests/${id}`
    )
    return toPullRequest(response.data)
  }, id)
}

export async function getPullRequestDiffStat(
  workspace: string,
  repo: string,
  id: number
): Promise<DiffStat> {
  return withRetry(async () => {
    const client = buildClient()
    const response = await client.get<{ values: BitbucketDiffstatEntry[] }>(
      `/repositories/${workspace}/${repo}/pullrequests/${id}/diffstat`,
      { params: { pagelen: 2000 } }
    )
    const values = response.data.values
    return {
      additions: values.reduce((sum, v) => sum + v.lines_added, 0),
      deletions: values.reduce((sum, v) => sum + v.lines_removed, 0),
      filesChanged: values.length,
    }
  }, id)
}

export async function getPullRequestDiff(
  workspace: string,
  repo: string,
  id: number
): Promise<string> {
  return withRetry(async () => {
    const client = buildClient()
    const response = await client.get<string>(
      `/repositories/${workspace}/${repo}/pullrequests/${id}/diff`,
      { responseType: 'text' }
    )
    return response.data
  }, id)
}

export async function approvePullRequest(
  workspace: string,
  repo: string,
  id: number
): Promise<void> {
  return withRetry(async () => {
    const client = buildClient()
    await client.post(`/repositories/${workspace}/${repo}/pullrequests/${id}/approve`)
  }, id)
}

export async function declinePullRequest(
  workspace: string,
  repo: string,
  id: number
): Promise<void> {
  return withRetry(async () => {
    const client = buildClient()
    await client.post(`/repositories/${workspace}/${repo}/pullrequests/${id}/decline`)
  }, id)
}

export async function postComment(
  workspace: string,
  repo: string,
  id: number,
  message: string,
  inline?: { path: string; line: number }
): Promise<void> {
  return withRetry(async () => {
    const client = buildClient()
    const body: Record<string, unknown> = { content: { raw: message } }
    if (inline) body.inline = { path: inline.path, to: inline.line }
    await client.post(`/repositories/${workspace}/${repo}/pullrequests/${id}/comments`, body)
  }, id)
}

export async function createPullRequest(
  workspace: string,
  repo: string,
  title: string,
  sourceBranch: string,
  targetBranch: string,
  description?: string,
  reviewers: ReviewerRef[] = []
): Promise<{ id: number; links: { html: { href: string } } }> {
  return withRetry(async () => {
    const client = buildClient()
    const body: Record<string, unknown> = {
      title,
      source: { branch: { name: sourceBranch } },
      destination: { branch: { name: targetBranch } },
    }
    if (description !== undefined) body.description = description
    if (reviewers.length > 0) body.reviewers = toReviewerPayload(reviewers)
    try {
      const response = await client.post<{ id: number; links: { html: { href: string } } }>(
        `/repositories/${workspace}/${repo}/pullrequests`,
        body
      )
      return response.data
    } catch (error) {
      if (axios.isAxiosError(error) && error.response?.status === 409) {
        throw new Error('A PR already exists for this branch.')
      }
      throw error
    }
  })
}

export async function updatePullRequest(
  workspace: string,
  repo: string,
  id: number,
  patch: UpdatePatch
): Promise<{ id: number; links: { html: { href: string } } }> {
  return withRetry(async () => {
    const client = buildClient()
    const response = await client.put<{ id: number; links: { html: { href: string } } }>(
      `/repositories/${workspace}/${repo}/pullrequests/${id}`,
      toUpdateBody(patch)
    )
    return response.data
  }, id)
}

function toUpdateBody(patch: UpdatePatch): Record<string, unknown> {
  const { reviewers, ...fields } = patch
  return reviewers === undefined ? fields : { ...fields, reviewers: toReviewerPayload(reviewers) }
}

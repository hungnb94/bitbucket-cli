export type PullRequest = {
  id: number
  title: string
  authorName: string
  authorUuid?: string
  authorAccountId?: string
  state: 'OPEN' | 'MERGED' | 'DECLINED' | 'SUPERSEDED'
  updatedOn: string
  description: string
  reviewerNames: string[]
  reviewerUuids: string[]
  reviewerAccountIds: Array<string | undefined>
  approvedByNames?: string[]
  closeSourceBranch: boolean
  sourceBranch: string
  destBranch: string
}

export type DiffStat = {
  additions: number
  deletions: number
  filesChanged: number
}

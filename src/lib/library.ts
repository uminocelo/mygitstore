import { invoke } from "@tauri-apps/api/core";

export interface RepoStatus {
  branch: string | null;
  dirty: boolean;
  ahead: number | null;
  behind: number | null;
  upstream: string | null;
  error: string | null;
}

export type ActionKind = "fetch" | "pull" | "push";
export type ActionState = "queued" | "running" | "ok" | "error";

export interface ActionJob {
  id: string;
  repo_id: string;
  kind: ActionKind;
  state: ActionState;
  error_code: string | null;
  message: string | null;
  started_at: string | null;
  finished_at: string | null;
}

export interface RepoCard {
  id: string;
  name: string;
  path: string;
  status?: RepoStatus | null;
  action?: ActionJob | null;
}

export interface RunActionResponse {
  job: ActionJob;
}

export type BulkState = "running" | "done";

export interface BulkRun {
  id: string;
  kind: ActionKind;
  repo_ids: string[];
  jobs: ActionJob[];
  state: BulkState;
}

export interface RunBulkResponse {
  bulk: BulkRun;
}

export interface ActionProgressPayload {
  bulk_id?: string | null;
  job: ActionJob;
}

export interface RemoteInfo {
  name: string;
  fetch_url: string;
  push_url: string;
}

export interface BranchInfo {
  name: string;
  is_current: boolean;
  is_remote: boolean;
  upstream: string | null;
  last_commit_sha: string;
  last_commit_subject: string;
  last_commit_relative: string;
}

export interface CommitNode {
  sha: string;
  short_sha: string;
  parents: string[];
  refs: string[];
  subject: string;
  author: string;
  relative_date: string;
}

export interface WorktreeInfo {
  path: string;
  head: string;
  branch: string | null;
  is_bare: boolean;
  is_detached: boolean;
}

export interface ChangedFile {
  code: string;
  path: string;
}

export interface RepoDetail {
  id: string;
  name: string;
  path: string;
  status: RepoStatus;
  remotes: RemoteInfo[];
  branches: BranchInfo[];
  commits: CommitNode[];
  worktrees: WorktreeInfo[];
  changed_files: ChangedFile[];
}

export interface RemoteRepo {
  name: string;
  full_name: string;
  description: string | null;
  clone_url: string;
  html_url: string;
  is_private: boolean;
  already_cloned: boolean;
}

export interface ListRemoteReposResponse {
  owner: string;
  repos: RemoteRepo[];
}

export interface CloneRepoResponse {
  name: string;
  path: string;
}

export interface RepoPullRequest {
  number: number;
  title: string;
  state: string;
  is_draft: boolean;
  head_branch: string;
  base_branch: string;
  author: string | null;
  url: string;
  updated_at: string;
  review_decision: string | null;
}

export interface RepoWorkflowRun {
  id: number;
  title: string;
  workflow_name: string;
  status: string;
  conclusion: string | null;
  head_branch: string;
  event: string;
  url: string;
  created_at: string;
}

export interface RepoGithubActivity {
  pull_requests: RepoPullRequest[];
  workflow_runs: RepoWorkflowRun[];
}

export interface ScanLibraryResponse {
  root_path: string;
  repos: RepoCard[];
}

export interface GetStatusResponse {
  statuses: Record<string, RepoStatus>;
}

export async function scanLibrary(
  rootPath?: string,
): Promise<ScanLibraryResponse> {
  return invoke<ScanLibraryResponse>(
    "scan_library",
    rootPath ? { root_path: rootPath } : {},
  );
}

export async function getStatus(paths: string[]): Promise<GetStatusResponse> {
  return invoke<GetStatusResponse>("get_status", { paths });
}

export async function openInFileManager(
  path: string,
): Promise<{ ok: boolean }> {
  return invoke<{ ok: boolean }>("open_in_file_manager", { path });
}

export async function openInEditor(path: string): Promise<{ ok: boolean }> {
  return invoke<{ ok: boolean }>("open_in_editor", { path });
}

export async function openInTerminal(path: string): Promise<{ ok: boolean }> {
  return invoke<{ ok: boolean }>("open_in_terminal", { path });
}

export async function getRepoDetail(path: string): Promise<RepoDetail> {
  return invoke<RepoDetail>("get_repo_detail", { path });
}

export async function getRepoCommitHistory(
  path: string,
  limit?: number,
): Promise<CommitNode[]> {
  return invoke<CommitNode[]>("get_repo_commit_history", { path, limit });
}

export async function getRepoGithubActivity(
  path: string,
): Promise<RepoGithubActivity> {
  return invoke<RepoGithubActivity>("get_repo_github_activity", { path });
}

export async function listRemoteRepos(
  owner?: string,
): Promise<ListRemoteReposResponse> {
  return invoke<ListRemoteReposResponse>(
    "list_remote_repos",
    owner?.trim() ? { owner: owner.trim() } : {},
  );
}

export async function cloneRemoteRepo(
  cloneUrl: string,
  name: string,
): Promise<CloneRepoResponse> {
  return invoke<CloneRepoResponse>("clone_remote_repo", {
    clone_url: cloneUrl,
    name,
  });
}

export async function runAction(
  path: string,
  kind: ActionKind,
): Promise<RunActionResponse> {
  return invoke<RunActionResponse>("run_action", { path, kind });
}

export async function runBulk(
  kind: ActionKind,
  paths?: string[],
  confirmed?: boolean,
): Promise<RunBulkResponse> {
  const payload: Record<string, unknown> = { kind };
  if (paths) payload.paths = paths;
  if (confirmed !== undefined) payload.confirmed = confirmed;
  return invoke<RunBulkResponse>("run_bulk", payload);
}

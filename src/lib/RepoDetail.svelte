<script lang="ts">
  import {
    buildGitGraphLayout,
    GRAPH_LANE_COLORS,
    type GitGraphLayout,
  } from "./gitGraph";
  import LiquidGlassModal from "./LiquidGlassModal.svelte";
  import {
    getRepoCommitHistory,
    type ActionJob,
    type ActionKind,
    type CommitNode,
    type RepoCard,
    type RepoDetail,
    type RepoGithubActivity,
    type RepoPullRequest,
    type RepoWorkflowRun,
  } from "./library";
  import { parseCommandError } from "./prefs";

  interface Props {
    repo: RepoCard;
    detail: RepoDetail | null;
    loading?: boolean;
    githubActivity?: RepoGithubActivity | null;
    loadingGithub?: boolean;
    githubError?: string | null;
    action?: ActionJob | null;
    onBack?: () => void;
    onRefresh?: () => void;
    onAction?: (repo: RepoCard, kind: ActionKind) => void;
    onOpenEditor?: (repo: RepoCard) => void;
    onOpenTerminal?: (repo: RepoCard) => void;
    onOpenFolder?: (repo: RepoCard) => void;
  }

  let {
    repo,
    detail,
    loading = false,
    githubActivity = null,
    loadingGithub = false,
    githubError = null,
    action = null,
    onBack,
    onRefresh,
    onAction,
    onOpenEditor,
    onOpenTerminal,
    onOpenFolder,
  }: Props = $props();

  const ICON_GRADIENTS = [
    "linear-gradient(135deg, #0a84ff, #5e5ce6)",
    "linear-gradient(135deg, #30d158, #00c7be)",
    "linear-gradient(135deg, #ff9f0a, #ff375f)",
    "linear-gradient(135deg, #bf5af2, #5e5ce6)",
    "linear-gradient(135deg, #64d2ff, #0a84ff)",
    "linear-gradient(135deg, #ff453a, #ff9f0a)",
  ];

  function gradientFor(name: string): string {
    let hash = 0;
    for (let i = 0; i < name.length; i += 1) {
      hash = (hash * 31 + name.charCodeAt(i)) >>> 0;
    }
    return ICON_GRADIENTS[hash % ICON_GRADIENTS.length];
  }

  let localBranches = $derived(
    detail ? detail.branches.filter((b) => !b.is_remote) : [],
  );
  let remoteBranches = $derived(
    detail ? detail.branches.filter((b) => b.is_remote) : [],
  );
  let isActionRunning = $derived(action?.state === "running");

  const LANE_SPACING = 16;
  const RAIL_PAD_X = 12;
  const DOT_Y = 17;

  const laneX = (lane: number): number => RAIL_PAD_X + lane * LANE_SPACING;

  let graphLayout = $derived.by((): GitGraphLayout => {
    if (!detail) return { rows: [], laneCount: 1, legend: [] };
    return buildGitGraphLayout(detail.commits);
  });

  let railWidth = $derived(
    Math.max(32, RAIL_PAD_X * 2 + (graphLayout.laneCount - 1) * LANE_SPACING),
  );

  type DetailModalKind =
    | "commits"
    | "prs"
    | "actions"
    | "branches"
    | "worktrees"
    | "working-tree"
    | null;

  let activeModal = $state<DetailModalKind>(null);
  let fullCommits = $state<CommitNode[] | null>(null);
  let loadingFullHistory = $state(false);
  let fullHistoryError = $state<string | null>(null);

  $effect(() => {
    void repo.path;
    activeModal = null;
    fullCommits = null;
    loadingFullHistory = false;
    fullHistoryError = null;
  });

  let fullGraphLayout = $derived.by((): GitGraphLayout => {
    if (!fullCommits) return { rows: [], laneCount: 1, legend: [] };
    return buildGitGraphLayout(fullCommits);
  });

  let fullRailWidth = $derived(
    Math.max(
      32,
      RAIL_PAD_X * 2 + (fullGraphLayout.laneCount - 1) * LANE_SPACING,
    ),
  );

  let previewPullRequests = $derived.by((): RepoPullRequest[] => {
    if (!githubActivity) return [];
    const open = githubActivity.pull_requests
      .filter((pr) => pr.state === "OPEN")
      .slice(0, 3);
    const merged = githubActivity.pull_requests
      .filter((pr) => pr.state === "MERGED")
      .slice(0, 2);
    return [...open, ...merged];
  });

  let previewWorkflowRuns = $derived(
    githubActivity ? githubActivity.workflow_runs.slice(0, 5) : [],
  );
  let previewLocalBranches = $derived(localBranches.slice(0, 5));
  let previewWorktrees = $derived(detail ? detail.worktrees.slice(0, 5) : []);
  let previewChangedFiles = $derived(
    detail ? detail.changed_files.slice(0, 5) : [],
  );

  async function openFullHistoryModal() {
    activeModal = "commits";
    if (fullCommits !== null || loadingFullHistory) return;
    const targetPath = repo.path;
    loadingFullHistory = true;
    fullHistoryError = null;
    try {
      const commits = await getRepoCommitHistory(targetPath, 500);
      if (repo.path !== targetPath) return;
      fullCommits = commits;
    } catch (err) {
      if (repo.path !== targetPath) return;
      fullHistoryError = parseCommandError(err).message;
    } finally {
      if (repo.path === targetPath) {
        loadingFullHistory = false;
      }
    }
  }

  function prStateLabel(pr: RepoPullRequest): string {
    if (pr.is_draft && pr.state === "OPEN") return "Draft";
    if (pr.state === "OPEN") return "Open";
    if (pr.state === "MERGED") return "Merged";
    if (pr.state === "CLOSED") return "Closed";
    return pr.state;
  }

  function prBadgeClass(pr: RepoPullRequest): string {
    if (pr.is_draft && pr.state === "OPEN") return "badge badge-neutral";
    if (pr.state === "OPEN") return "badge badge-ok";
    if (pr.state === "MERGED") return "badge badge-merged";
    return "badge badge-danger";
  }

  function runStatusLabel(run: RepoWorkflowRun): string {
    if (run.status !== "completed") {
      return run.status.replace(/_/g, " ");
    }
    return run.conclusion ?? "completed";
  }

  function runBadgeClass(run: RepoWorkflowRun): string {
    if (run.status !== "completed") return "badge badge-warn";
    switch (run.conclusion) {
      case "success":
        return "badge badge-ok";
      case "failure":
      case "timed_out":
      case "startup_failure":
        return "badge badge-danger";
      default:
        return "badge badge-neutral";
    }
  }

  function formatShortDate(iso: string): string {
    const parsed = new Date(iso);
    if (Number.isNaN(parsed.getTime())) return iso;
    return parsed.toLocaleDateString(undefined, {
      month: "short",
      day: "numeric",
    });
  }
</script>

{#snippet commitGraphView(
  commits: CommitNode[],
  layout: GitGraphLayout,
  width: number,
)}
  {#if layout.legend.length > 0}
    <div class="graph-legend" aria-label="Branch color legend">
      {#each layout.legend as item (item.color)}
        <span class="legend-pill">
          <span class="legend-dot" style={`background: ${item.color};`}></span>
          <span>{item.label}</span>
        </span>
      {/each}
    </div>
  {/if}

  <div class="commit-graph">
    {#each commits as commit, idx (commit.sha)}
      {@const row = layout.rows[idx] ?? {
        lane: 0,
        color: GRAPH_LANE_COLORS[0],
        isMerge: false,
        passThrough: [],
        incoming: [],
        outgoing: [],
      }}
      {@const nodeX = laneX(row.lane)}
      <div class="commit-row">
        <div
          class="graph-rail"
          style={`width: ${width}px;`}
          aria-hidden="true"
        >
          <svg
            class="rail-svg-top"
            width={width}
            height={DOT_Y}
            viewBox={`0 0 ${width} ${DOT_Y}`}
          >
            {#each row.passThrough as seg (seg.lane)}
              {@const x = laneX(seg.lane)}
              <line
                x1={x}
                y1={0}
                x2={x}
                y2={DOT_Y}
                stroke={seg.color}
                stroke-width="2"
                stroke-linecap="round"
              />
            {/each}
            {#each row.incoming as seg (`in-${seg.lane}`)}
              {@const x = laneX(seg.lane)}
              {#if seg.lane === row.lane}
                <line
                  x1={x}
                  y1={0}
                  x2={nodeX}
                  y2={DOT_Y}
                  stroke={seg.color}
                  stroke-width="2"
                  stroke-linecap="round"
                />
              {:else}
                <path
                  d={`M ${x} 0 C ${x} ${DOT_Y * 0.55}, ${nodeX} ${DOT_Y * 0.45}, ${nodeX} ${DOT_Y}`}
                  fill="none"
                  stroke={seg.color}
                  stroke-width="2"
                  stroke-linecap="round"
                />
              {/if}
            {/each}
          </svg>

          <svg
            class="rail-svg-bottom"
            width={width}
            viewBox={`0 0 ${width} 36`}
            preserveAspectRatio="none"
          >
            {#each row.passThrough as seg (seg.lane)}
              {@const x = laneX(seg.lane)}
              <line
                x1={x}
                y1={0}
                x2={x}
                y2={36}
                stroke={seg.color}
                stroke-width="2"
                vector-effect="non-scaling-stroke"
              />
            {/each}
            {#each row.outgoing as edge, edgeIdx (`out-${edge.toLane}-${edgeIdx}`)}
              {@const targetX = laneX(edge.toLane)}
              {#if edge.toLane === row.lane}
                <line
                  x1={nodeX}
                  y1={0}
                  x2={targetX}
                  y2={36}
                  stroke={edge.color}
                  stroke-width="2"
                  vector-effect="non-scaling-stroke"
                />
              {:else}
                <path
                  d={`M ${nodeX} 0 C ${nodeX} 18, ${targetX} 18, ${targetX} 36`}
                  fill="none"
                  stroke={edge.color}
                  stroke-width="2"
                  vector-effect="non-scaling-stroke"
                />
              {/if}
            {/each}
          </svg>

          <span
            class={row.isMerge ? "rail-dot rail-dot-merge" : "rail-dot"}
            style={`left: ${nodeX}px; top: ${DOT_Y}px; background: ${row.color}; box-shadow: 0 0 0 2px var(--surface);`}
          >
            {#if row.isMerge}
              <span class="rail-dot-inner"></span>
            {/if}
          </span>
        </div>
        <div class="commit-body">
          <div class="commit-top">
            <span class="commit-subject">{commit.subject}</span>
            {#each commit.refs as refName (refName)}
              <span class="ref-pill">{refName}</span>
            {/each}
          </div>
          <div class="commit-meta">
            <code>{commit.short_sha}</code>
            <span>·</span>
            <span>{commit.author}</span>
            <span>·</span>
            <span>{commit.relative_date}</span>
          </div>
        </div>
      </div>
    {/each}
  </div>
{/snippet}

{#snippet prRowItem(pr: RepoPullRequest)}
  <li class="item-row">
    <div class="item-main">
      <span class="item-title">
        <span class={prBadgeClass(pr)}>{prStateLabel(pr)}</span>
        <a class="gh-link" href={pr.url} target="_blank" rel="noreferrer">
          #{pr.number} {pr.title}
        </a>
        {#if pr.review_decision === "APPROVED"}
          <span class="badge badge-ok">Approved</span>
        {:else if pr.review_decision === "CHANGES_REQUESTED"}
          <span class="badge badge-warn">Changes</span>
        {/if}
      </span>
      <span class="item-sub">
        {pr.head_branch} → {pr.base_branch}
        {#if pr.author}
          · @{pr.author}
        {/if}
      </span>
    </div>
    <span class="item-right">{formatShortDate(pr.updated_at)}</span>
  </li>
{/snippet}

{#snippet runRowItem(run: RepoWorkflowRun)}
  <li class="item-row">
    <div class="item-main">
      <span class="item-title">
        <span class={runBadgeClass(run)}>{runStatusLabel(run)}</span>
        <a class="gh-link" href={run.url} target="_blank" rel="noreferrer">
          {run.title}
        </a>
      </span>
      <span class="item-sub">
        {run.workflow_name} · {run.head_branch} · {run.event}
      </span>
    </div>
    <span class="item-right">{formatShortDate(run.created_at)}</span>
  </li>
{/snippet}

<section class="detail-page" aria-label={`Repository details for ${repo.name}`}>
  <div class="detail-topbar">
    <button type="button" class="back-btn" onclick={onBack}>
      ‹ Back
    </button>

    <button
      type="button"
      class="pill-btn"
      disabled={loading}
      onclick={onRefresh}
    >
      {loading ? "Refreshing…" : "Refresh details"}
    </button>
  </div>

  <header class="detail-hero">
    <div
      class="hero-icon"
      style={`background: ${gradientFor(repo.name)}`}
      aria-hidden="true"
    >
      {repo.name.slice(0, 1).toUpperCase()}
    </div>

    <div class="hero-main">
      <h2>{repo.name}</h2>
      <p class="hero-path">{repo.path}</p>

      {#if detail}
        <div class="hero-badges">
          <span class="badge badge-branch">
            {detail.status.branch ?? "unknown"}
          </span>
          {#if detail.status.upstream}
            <span class="badge badge-neutral">{detail.status.upstream}</span>
          {:else}
            <span class="badge badge-neutral">No upstream</span>
          {/if}
          {#if detail.status.dirty}
            <span class="badge badge-warn">
              {detail.changed_files.length} changed
            </span>
          {:else}
            <span class="badge badge-ok">Clean</span>
          {/if}
          {#if (detail.status.ahead ?? 0) > 0}
            <span class="badge badge-info">↑{detail.status.ahead} ahead</span>
          {/if}
          {#if (detail.status.behind ?? 0) > 0}
            <span class="badge badge-warn">↓{detail.status.behind} behind</span>
          {/if}
        </div>
      {/if}

      <div class="hero-actions">
        <button
          type="button"
          class="store-pill"
          disabled={isActionRunning}
          onclick={() => onAction?.(repo, "fetch")}
        >
          {isActionRunning && action?.kind === "fetch" ? "Fetching…" : "Fetch"}
        </button>
        <button
          type="button"
          class="store-pill store-pill-primary"
          disabled={isActionRunning}
          onclick={() => onAction?.(repo, "pull")}
        >
          {isActionRunning && action?.kind === "pull" ? "Pulling…" : "Pull"}
        </button>
        <button
          type="button"
          class="store-pill"
          disabled={isActionRunning}
          onclick={() => onAction?.(repo, "push")}
        >
          {isActionRunning && action?.kind === "push" ? "Pushing…" : "Push"}
        </button>
        <span class="divider"></span>
        <button
          type="button"
          class="store-pill store-pill-ghost"
          onclick={() => onOpenEditor?.(repo)}
        >
          Editor
        </button>
        <button
          type="button"
          class="store-pill store-pill-ghost"
          onclick={() => onOpenTerminal?.(repo)}
        >
          Terminal
        </button>
        <button
          type="button"
          class="store-pill store-pill-ghost"
          onclick={() => onOpenFolder?.(repo)}
        >
          Open folder
        </button>
      </div>

      {#if action?.state === "error" && action.message}
        <p class="action-msg action-msg-err" role="status">{action.message}</p>
      {:else if action?.state === "ok"}
        <p class="action-msg action-msg-ok" role="status">
          Completed {action.kind}
        </p>
      {/if}
    </div>
  </header>

  {#if loading && !detail}
    <p class="loading-detail">Loading repository details…</p>
  {:else if detail}
    <div class="metrics-strip">
      <div class="metric-card">
        <span class="metric-label">Local Branches</span>
        <strong class="metric-value">{localBranches.length}</strong>
      </div>
      <div class="metric-card">
        <span class="metric-label">Remotes</span>
        <strong class="metric-value">{detail.remotes.length}</strong>
      </div>
      <div class="metric-card">
        <span class="metric-label">Worktrees</span>
        <strong class="metric-value">{detail.worktrees.length}</strong>
      </div>
      <div class="metric-card">
        <span class="metric-label">Changed Files</span>
        <strong class="metric-value">{detail.changed_files.length}</strong>
      </div>
    </div>

    <div class="detail-grid">
      <section class="panel panel-wide" aria-label="Git commit graph">
        <div class="panel-header">
          <h3>Git Graph</h3>
          <div class="panel-header-actions">
            <span class="panel-meta">Recent {detail.commits.length} commits</span>
            {#if detail.commits.length > 0}
              <button
                type="button"
                class="show-all-btn"
                onclick={openFullHistoryModal}
              >
                View full history
              </button>
            {/if}
          </div>
        </div>

        {#if detail.commits.length === 0}
          <p class="empty-note">No commits yet in this repository.</p>
        {:else}
          {@render commitGraphView(detail.commits, graphLayout, railWidth)}
        {/if}
      </section>

      <section class="panel" aria-label="Pull requests">
        <div class="panel-header">
          <h3>Pull Requests</h3>
          <div class="panel-header-actions">
            <span class="panel-meta">
              {#if loadingGithub}
                Loading…
              {:else}
                {githubActivity?.pull_requests.length ?? 0}
              {/if}
            </span>
            {#if githubActivity && githubActivity.pull_requests.length > 0}
              <button
                type="button"
                class="show-all-btn"
                onclick={() => (activeModal = "prs")}
              >
                Show all ({githubActivity.pull_requests.length})
              </button>
            {/if}
          </div>
        </div>
        {#if loadingGithub && !githubActivity}
          <p class="empty-note">Fetching pull requests from GitHub…</p>
        {:else if githubError}
          <p class="empty-note">{githubError}</p>
        {:else if !githubActivity || githubActivity.pull_requests.length === 0}
          <p class="empty-note">No pull requests found.</p>
        {:else if previewPullRequests.length === 0}
          <p class="empty-note">
            No recent open or merged PRs. Click Show all to view closed PRs.
          </p>
        {:else}
          <ul class="item-list">
            {#each previewPullRequests as pr (pr.number)}
              {@render prRowItem(pr)}
            {/each}
          </ul>
        {/if}
      </section>

      <section class="panel" aria-label="GitHub Actions">
        <div class="panel-header">
          <h3>GitHub Actions</h3>
          <div class="panel-header-actions">
            <span class="panel-meta">
              {#if loadingGithub}
                Loading…
              {:else}
                {githubActivity?.workflow_runs.length ?? 0}
              {/if}
            </span>
            {#if githubActivity && githubActivity.workflow_runs.length > 5}
              <button
                type="button"
                class="show-all-btn"
                onclick={() => (activeModal = "actions")}
              >
                Show all ({githubActivity.workflow_runs.length})
              </button>
            {/if}
          </div>
        </div>
        {#if loadingGithub && !githubActivity}
          <p class="empty-note">Fetching workflow runs from GitHub…</p>
        {:else if githubError}
          <p class="empty-note">{githubError}</p>
        {:else if !githubActivity || githubActivity.workflow_runs.length === 0}
          <p class="empty-note">No workflow runs found.</p>
        {:else}
          <ul class="item-list">
            {#each previewWorkflowRuns as run (run.id)}
              {@render runRowItem(run)}
            {/each}
          </ul>
        {/if}
      </section>

      <section class="panel" aria-label="Local branches">
        <div class="panel-header">
          <h3>Local Branches</h3>
          <div class="panel-header-actions">
            <span class="panel-meta">{localBranches.length}</span>
            {#if localBranches.length > 5}
              <button
                type="button"
                class="show-all-btn"
                onclick={() => (activeModal = "branches")}
              >
                Show all ({localBranches.length})
              </button>
            {/if}
          </div>
        </div>
        {#if localBranches.length === 0}
          <p class="empty-note">No local branches.</p>
        {:else}
          <ul class="item-list">
            {#each previewLocalBranches as br (br.name)}
              <li class="item-row">
                <div class="item-main">
                  <span class="item-title">
                    {br.name}
                    {#if br.is_current}
                      <span class="badge badge-info">Current</span>
                    {/if}
                  </span>
                  <span class="item-sub">
                    {br.upstream ? `Tracks ${br.upstream}` : "No upstream"} ·
                    {br.last_commit_subject}
                  </span>
                </div>
                <span class="item-right">{br.last_commit_relative}</span>
              </li>
            {/each}
          </ul>
        {/if}
      </section>

      <section class="panel" aria-label="Worktrees">
        <div class="panel-header">
          <h3>Worktrees</h3>
          <div class="panel-header-actions">
            <span class="panel-meta">{detail.worktrees.length}</span>
            {#if detail.worktrees.length > 5}
              <button
                type="button"
                class="show-all-btn"
                onclick={() => (activeModal = "worktrees")}
              >
                Show all ({detail.worktrees.length})
              </button>
            {/if}
          </div>
        </div>
        {#if detail.worktrees.length === 0}
          <p class="empty-note">No worktrees found.</p>
        {:else}
          <ul class="item-list">
            {#each previewWorktrees as wt (wt.path)}
              <li class="item-row">
                <div class="item-main">
                  <span class="item-title">
                    {wt.branch ?? (wt.is_detached ? "Detached HEAD" : "Bare")}
                    <code>{wt.head}</code>
                  </span>
                  <span class="item-sub" title={wt.path}>{wt.path}</span>
                </div>
              </li>
            {/each}
          </ul>
        {/if}
      </section>

      <section class="panel" aria-label="Remotes">
        <div class="panel-header">
          <h3>Remotes</h3>
          <span class="panel-meta">{detail.remotes.length}</span>
        </div>
        {#if detail.remotes.length === 0}
          <p class="empty-note">No remotes configured.</p>
        {:else}
          <ul class="item-list">
            {#each detail.remotes as remote (remote.name)}
              <li class="item-row">
                <div class="item-main">
                  <span class="item-title">{remote.name}</span>
                  <span class="item-sub" title={remote.fetch_url}>
                    {remote.fetch_url}
                  </span>
                </div>
              </li>
            {/each}
          </ul>
        {/if}
      </section>

      <section class="panel" aria-label="Working tree changes">
        <div class="panel-header">
          <h3>Working Tree</h3>
          <div class="panel-header-actions">
            <span class="panel-meta">{detail.changed_files.length}</span>
            {#if detail.changed_files.length > 5}
              <button
                type="button"
                class="show-all-btn"
                onclick={() => (activeModal = "working-tree")}
              >
                Show all ({detail.changed_files.length})
              </button>
            {/if}
          </div>
        </div>
        {#if detail.changed_files.length === 0}
          <p class="empty-note">Working tree is clean.</p>
        {:else}
          <ul class="item-list">
            {#each previewChangedFiles as file (file.path)}
              <li class="item-row">
                <div class="item-main">
                  <span class="item-title">
                    <span class="badge badge-warn">{file.code}</span>
                    {file.path}
                  </span>
                </div>
              </li>
            {/each}
          </ul>
        {/if}
      </section>

      {#if remoteBranches.length > 0}
        <section class="panel panel-wide" aria-label="Remote branches">
          <div class="panel-header">
            <h3>Remote Branches</h3>
            <span class="panel-meta">{remoteBranches.length}</span>
          </div>
          <div class="remote-branch-chips">
            {#each remoteBranches.slice(0, 24) as rbr (rbr.name)}
              <span class="badge badge-neutral" title={rbr.last_commit_subject}>
                {rbr.name}
              </span>
            {/each}
          </div>
        </section>
      {/if}
    </div>
  {/if}

<LiquidGlassModal
  open={activeModal === "commits"}
  title="Full Git History"
  subtitle={fullCommits ? `${fullCommits.length} commits` : undefined}
  wide={true}
  onClose={() => (activeModal = null)}
>
  {#if loadingFullHistory}
    <p class="empty-note">Loading full commit history…</p>
  {:else if fullHistoryError}
    <p class="empty-note">{fullHistoryError}</p>
  {:else if fullCommits && fullCommits.length > 0}
    {@render commitGraphView(fullCommits, fullGraphLayout, fullRailWidth)}
  {:else}
    <p class="empty-note">No commits found.</p>
  {/if}
</LiquidGlassModal>

<LiquidGlassModal
  open={activeModal === "prs"}
  title="All Pull Requests"
  subtitle={`${githubActivity?.pull_requests.length ?? 0} PRs`}
  onClose={() => (activeModal = null)}
>
  {#if githubActivity && githubActivity.pull_requests.length > 0}
    <ul class="item-list">
      {#each githubActivity.pull_requests as pr (pr.number)}
        {@render prRowItem(pr)}
      {/each}
    </ul>
  {:else}
    <p class="empty-note">No pull requests found.</p>
  {/if}
</LiquidGlassModal>

<LiquidGlassModal
  open={activeModal === "actions"}
  title="All GitHub Actions"
  subtitle={`${githubActivity?.workflow_runs.length ?? 0} runs`}
  onClose={() => (activeModal = null)}
>
  {#if githubActivity && githubActivity.workflow_runs.length > 0}
    <ul class="item-list">
      {#each githubActivity.workflow_runs as run (run.id)}
        {@render runRowItem(run)}
      {/each}
    </ul>
  {:else}
    <p class="empty-note">No workflow runs found.</p>
  {/if}
</LiquidGlassModal>

<LiquidGlassModal
  open={activeModal === "branches"}
  title="All Local Branches"
  subtitle={`${localBranches.length} branches`}
  onClose={() => (activeModal = null)}
>
  <ul class="item-list">
    {#each localBranches as br (br.name)}
      <li class="item-row">
        <div class="item-main">
          <span class="item-title">
            {br.name}
            {#if br.is_current}
              <span class="badge badge-info">Current</span>
            {/if}
          </span>
          <span class="item-sub">
            {br.upstream ? `Tracks ${br.upstream}` : "No upstream"} ·
            {br.last_commit_subject}
          </span>
        </div>
        <span class="item-right">{br.last_commit_relative}</span>
      </li>
    {/each}
  </ul>
</LiquidGlassModal>

<LiquidGlassModal
  open={activeModal === "worktrees"}
  title="All Worktrees"
  subtitle={`${detail?.worktrees.length ?? 0} worktrees`}
  onClose={() => (activeModal = null)}
>
  {#if detail}
    <ul class="item-list">
      {#each detail.worktrees as wt (wt.path)}
        <li class="item-row">
          <div class="item-main">
            <span class="item-title">
              {wt.branch ?? (wt.is_detached ? "Detached HEAD" : "Bare")}
              <code>{wt.head}</code>
            </span>
            <span class="item-sub" title={wt.path}>{wt.path}</span>
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</LiquidGlassModal>

<LiquidGlassModal
  open={activeModal === "working-tree"}
  title="Working Tree Changes"
  subtitle={`${detail?.changed_files.length ?? 0} files`}
  onClose={() => (activeModal = null)}
>
  {#if detail}
    <ul class="item-list">
      {#each detail.changed_files as file (file.path)}
        <li class="item-row">
          <div class="item-main">
            <span class="item-title">
              <span class="badge badge-warn">{file.code}</span>
              {file.path}
            </span>
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</LiquidGlassModal>
</section>

<style>
  .detail-page {
    max-width: 1080px;
    margin: 0 auto;
  }

  .detail-topbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 1.25rem;
  }

  .back-btn,
  .pill-btn {
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    border-radius: 999px;
    padding: 0.44rem 0.95rem;
    font-size: 0.85rem;
    font-weight: 600;
    cursor: pointer;
  }

  .back-btn:hover,
  .pill-btn:hover:not(:disabled) {
    border-color: var(--accent);
  }

  .detail-hero {
    display: flex;
    flex-wrap: wrap;
    gap: 1.35rem;
    padding: 1.5rem;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 22px;
    box-shadow: var(--shadow-card);
    margin-bottom: 1.25rem;
  }

  .hero-icon {
    width: 78px;
    height: 78px;
    border-radius: 20px;
    display: grid;
    place-items: center;
    font-size: 2rem;
    font-weight: 750;
    color: #ffffff;
    flex-shrink: 0;
    box-shadow: 0 8px 20px rgba(0, 0, 0, 0.14);
  }

  .hero-main {
    flex: 1;
    min-width: 240px;
  }

  h2 {
    margin: 0;
    font-size: 1.65rem;
    font-weight: 750;
    letter-spacing: -0.02em;
  }

  .hero-path {
    margin: 0.2rem 0 0.75rem;
    font-size: 0.84rem;
    color: var(--muted);
    word-break: break-all;
  }

  .hero-badges {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    margin-bottom: 1rem;
  }

  .hero-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.45rem;
  }

  .divider {
    width: 1px;
    height: 18px;
    background: var(--border-strong);
    margin: 0 0.25rem;
  }

  .action-msg {
    margin: 0.75rem 0 0;
    font-size: 0.82rem;
    padding: 0.4rem 0.65rem;
    border-radius: 10px;
  }

  .action-msg-err {
    background: var(--danger-bg);
    color: var(--danger-text);
  }

  .action-msg-ok {
    background: var(--ok-bg);
    color: var(--ok-text);
  }

  .metrics-strip {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
    gap: 0.85rem;
    margin-bottom: 1.25rem;
  }

  .metric-card {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 16px;
    padding: 0.9rem 1.1rem;
    box-shadow: var(--shadow-card);
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
  }

  .metric-label {
    font-size: 0.74rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--muted);
  }

  .metric-value {
    font-size: 1.45rem;
    font-weight: 750;
  }

  .detail-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 1rem;
  }

  .panel {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 18px;
    padding: 1.15rem 1.25rem;
    box-shadow: var(--shadow-card);
  }

  .panel-wide {
    grid-column: 1 / -1;
  }

  .panel-header {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    margin-bottom: 0.85rem;
  }

  .panel-header h3 {
    margin: 0;
    font-size: 1.02rem;
    font-weight: 700;
  }

  .panel-meta {
    font-size: 0.78rem;
    color: var(--muted);
    font-weight: 600;
  }

  .empty-note,
  .loading-detail {
    margin: 0;
    color: var(--muted);
    font-size: 0.88rem;
  }

  .commit-graph {
    display: flex;
    flex-direction: column;
  }

  .commit-row {
    display: flex;
    align-items: stretch;
    gap: 0.65rem;
  }

  .graph-rail {
    position: relative;
    flex-shrink: 0;
    align-self: stretch;
    min-height: 44px;
  }

  .rail-svg-top {
    position: absolute;
    left: 0;
    top: 0;
    display: block;
    overflow: visible;
  }

  .rail-svg-bottom {
    position: absolute;
    left: 0;
    top: 17px;
    bottom: 0;
    height: calc(100% - 17px);
    display: block;
    overflow: visible;
  }

  .rail-dot {
    position: absolute;
    width: 10px;
    height: 10px;
    border-radius: 999px;
    transform: translate(-50%, -50%);
    display: grid;
    place-items: center;
    z-index: 2;
  }

  .rail-dot-merge {
    width: 13px;
    height: 13px;
  }

  .rail-dot-inner {
    width: 5px;
    height: 5px;
    border-radius: 999px;
    background: var(--surface);
  }

  .commit-body {
    flex: 1;
    min-width: 0;
    padding: 8px 0;
    border-bottom: 1px solid var(--border);
  }

  .commit-row:last-child .commit-body {
    border-bottom: none;
  }

  .commit-top {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem;
  }

  .commit-subject {
    font-size: 0.88rem;
    font-weight: 600;
  }

  .ref-pill {
    font-size: 0.7rem;
    font-weight: 700;
    padding: 0.1rem 0.45rem;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent);
  }

  .commit-meta {
    margin-top: 0.15rem;
    font-size: 0.76rem;
    color: var(--muted);
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
  }

  .item-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.65rem;
  }

  .item-row {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 0.75rem;
    padding-bottom: 0.65rem;
    border-bottom: 1px solid var(--border);
  }

  .item-row:last-child {
    padding-bottom: 0;
    border-bottom: none;
  }

  .item-main {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
  }

  .item-title {
    font-size: 0.88rem;
    font-weight: 600;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem;
    word-break: break-word;
  }

  .item-sub {
    font-size: 0.76rem;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .item-right {
    font-size: 0.74rem;
    color: var(--muted);
    white-space: nowrap;
  }

  .remote-branch-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
  }

  .badge {
    font-size: 0.73rem;
    font-weight: 600;
    padding: 0.18rem 0.55rem;
    border-radius: 999px;
  }

  .badge-branch {
    background: var(--pill-bg);
    color: var(--text);
  }

  .badge-ok {
    background: var(--ok-bg);
    color: var(--ok-text);
  }

  .badge-warn {
    background: var(--warn-bg);
    color: var(--warn-text);
  }

  .badge-info {
    background: var(--accent-soft);
    color: var(--accent);
  }

  .badge-neutral {
    background: var(--pill-bg);
    color: var(--muted);
  }

  .badge-danger {
    background: rgba(255, 69, 58, 0.14);
    color: #ff453a;
  }

  .badge-merged {
    background: rgba(191, 90, 242, 0.15);
    color: #bf5af2;
  }

  .gh-link {
    color: inherit;
    text-decoration: none;
  }

  .gh-link:hover {
    color: var(--accent);
    text-decoration: underline;
  }

  .panel-header-actions {
    display: flex;
    align-items: center;
    gap: 0.55rem;
  }

  .show-all-btn {
    border: 1px solid var(--border);
    background: var(--pill-bg);
    color: var(--accent);
    border-radius: 999px;
    padding: 0.22rem 0.65rem;
    font-size: 0.72rem;
    font-weight: 700;
    cursor: pointer;
    transition: background 120ms ease;
  }

  .show-all-btn:hover {
    background: var(--accent-soft);
  }

  .graph-legend {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    margin-bottom: 0.75rem;
  }

  .legend-pill {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    padding: 0.16rem 0.55rem;
    border-radius: 999px;
    background: var(--pill-bg);
    border: 1px solid var(--border);
    font-size: 0.73rem;
    font-weight: 600;
    color: var(--ink);
  }

  .legend-dot {
    width: 8px;
    height: 8px;
    border-radius: 999px;
    flex-shrink: 0;
  }

  .store-pill {
    border: none;
    background: var(--pill-bg);
    color: var(--accent);
    border-radius: 999px;
    padding: 0.4rem 0.9rem;
    font-size: 0.8rem;
    font-weight: 700;
    cursor: pointer;
  }

  .store-pill-primary {
    background: var(--accent);
    color: var(--accent-text);
  }

  .store-pill-ghost {
    background: transparent;
    color: var(--muted);
    border: 1px solid var(--border);
  }

  @media (max-width: 820px) {
    .detail-grid {
      grid-template-columns: 1fr;
    }
  }
</style>

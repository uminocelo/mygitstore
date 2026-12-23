<script lang="ts">
  import type {
    ActionJob,
    ActionKind,
    RepoCard,
    RepoDetail,
  } from "./library";

  interface Props {
    repo: RepoCard;
    detail: RepoDetail | null;
    loading?: boolean;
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

  const LANE_COLORS = ["#0a84ff", "#30d158", "#ff9f0a", "#bf5af2", "#ff375f"];

  interface GraphRow {
    lane: number;
    color: string;
    isMerge: boolean;
  }

  let graphRows = $derived.by((): GraphRow[] => {
    if (!detail) return [];
    const activeLanes: (string | null)[] = [];
    return detail.commits.map((commit) => {
      let lane = activeLanes.indexOf(commit.sha);
      if (lane === -1) {
        lane = activeLanes.indexOf(null);
        if (lane === -1) {
          lane = activeLanes.length;
          activeLanes.push(commit.sha);
        } else {
          activeLanes[lane] = commit.sha;
        }
      }

      const firstParent = commit.parents[0] ?? null;
      activeLanes[lane] = firstParent;

      for (let i = 1; i < commit.parents.length; i += 1) {
        const p = commit.parents[i];
        if (!activeLanes.includes(p)) {
          const empty = activeLanes.indexOf(null);
          if (empty === -1) activeLanes.push(p);
          else activeLanes[empty] = p;
        }
      }

      return {
        lane: Math.min(lane, 4),
        color: LANE_COLORS[lane % LANE_COLORS.length],
        isMerge: commit.parents.length > 1,
      };
    });
  });
</script>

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
          <span class="panel-meta">Recent {detail.commits.length} commits</span>
        </div>

        {#if detail.commits.length === 0}
          <p class="empty-note">No commits yet in this repository.</p>
        {:else}
          <div class="commit-graph">
            {#each detail.commits as commit, idx (commit.sha)}
              {@const row = graphRows[idx] ?? {
                lane: 0,
                color: LANE_COLORS[0],
                isMerge: false,
              }}
              <div class="commit-row">
                <div class="graph-rail" aria-hidden="true">
                  <span class="rail-line"></span>
                  <span
                    class={row.isMerge
                      ? "rail-dot rail-dot-merge"
                      : "rail-dot"}
                    style={`left: ${10 + row.lane * 14}px; background: ${row.color};`}
                  ></span>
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
        {/if}
      </section>

      <section class="panel" aria-label="Local branches">
        <div class="panel-header">
          <h3>Local Branches</h3>
          <span class="panel-meta">{localBranches.length}</span>
        </div>
        {#if localBranches.length === 0}
          <p class="empty-note">No local branches.</p>
        {:else}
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
        {/if}
      </section>

      <section class="panel" aria-label="Worktrees">
        <div class="panel-header">
          <h3>Worktrees</h3>
          <span class="panel-meta">{detail.worktrees.length}</span>
        </div>
        {#if detail.worktrees.length === 0}
          <p class="empty-note">No worktrees found.</p>
        {:else}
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
          <span class="panel-meta">{detail.changed_files.length}</span>
        </div>
        {#if detail.changed_files.length === 0}
          <p class="empty-note">Working tree is clean.</p>
        {:else}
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
    gap: 0.75rem;
    padding: 0.45rem 0;
    border-bottom: 1px solid var(--border);
  }

  .commit-row:last-child {
    border-bottom: none;
  }

  .graph-rail {
    position: relative;
    width: 78px;
    flex-shrink: 0;
  }

  .rail-line {
    position: absolute;
    left: 14px;
    top: -6px;
    bottom: -6px;
    width: 2px;
    background: var(--border-strong);
  }

  .rail-dot {
    position: absolute;
    top: 7px;
    width: 10px;
    height: 10px;
    border-radius: 999px;
    border: 2px solid var(--surface);
  }

  .rail-dot-merge {
    width: 12px;
    height: 12px;
    top: 6px;
  }

  .commit-body {
    flex: 1;
    min-width: 0;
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

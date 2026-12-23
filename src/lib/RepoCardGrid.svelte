<script lang="ts">
  import type {
    ActionJob,
    ActionKind,
    BulkRun,
    RepoCard,
    RepoStatus,
  } from "./library";

  export type ShelfFilter = "all" | "updates" | "dirty" | "local";

  interface Props {
    rootPath: string;
    repos: RepoCard[];
    statuses?: Record<string, RepoStatus>;
    actions?: Record<string, ActionJob>;
    selectedPaths?: Record<string, boolean>;
    bulkRun?: BulkRun | null;
    loadingStatusPaths?: Record<string, boolean>;
    scanning?: boolean;
    activeFilter?: ShelfFilter;
    searchQuery?: string;
    onRefresh?: () => void;
    onOpenFolder?: (repo: RepoCard) => void;
    onOpenEditor?: (repo: RepoCard) => void;
    onOpenTerminal?: (repo: RepoCard) => void;
    onAction?: (repo: RepoCard, kind: ActionKind) => void;
    onToggleSelect?: (repo: RepoCard) => void;
    onSelectAll?: () => void;
    onClearSelection?: () => void;
    onBulkAction?: (kind: ActionKind) => void;
    onFilterChange?: (filter: ShelfFilter) => void;
    onSearchChange?: (query: string) => void;
    onRetryBulkJob?: (repoPath: string, kind: ActionKind) => void;
    onDismissBulkReport?: () => void;
    onSelectRepo?: (repo: RepoCard) => void;
  }

  let {
    rootPath,
    repos,
    statuses = {},
    actions = {},
    selectedPaths = {},
    bulkRun = null,
    loadingStatusPaths = {},
    scanning = false,
    activeFilter = "all",
    searchQuery = "",
    onRefresh,
    onOpenFolder,
    onOpenEditor,
    onOpenTerminal,
    onAction,
    onToggleSelect,
    onSelectAll,
    onClearSelection,
    onBulkAction,
    onFilterChange,
    onSearchChange,
    onRetryBulkJob,
    onDismissBulkReport,
    onSelectRepo,
  }: Props = $props();

  let showBulkDetails = $state(false);

  const ACTION_LABELS: Record<
    ActionKind,
    { idle: string; busy: string; done: string }
  > = {
    fetch: { idle: "Fetch", busy: "Fetching…", done: "Fetched" },
    pull: { idle: "Pull", busy: "Pulling…", done: "Pulled" },
    push: { idle: "Push", busy: "Pushing…", done: "Pushed" },
  };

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

  function statusFor(repo: RepoCard): RepoStatus | null {
    return statuses[repo.path] ?? repo.status ?? null;
  }

  let selectedCount = $derived(
    repos.filter((repo) => Boolean(selectedPaths[repo.path])).length,
  );
  let isBulkRunning = $derived(bulkRun?.state === "running");
  let bulkDoneCount = $derived(
    bulkRun
      ? bulkRun.jobs.filter((j) => j.state === "ok" || j.state === "error")
          .length
      : 0,
  );
  let bulkOkJobs = $derived(
    bulkRun ? bulkRun.jobs.filter((j) => j.state === "ok") : [],
  );
  let bulkOkCount = $derived(bulkOkJobs.length);
  let bulkFailedJobs = $derived(
    bulkRun ? bulkRun.jobs.filter((j) => j.state === "error") : [],
  );

  let updatesCount = $derived(
    repos.filter((r) => (statusFor(r)?.behind ?? 0) > 0).length,
  );
  let dirtyCount = $derived(
    repos.filter((r) => Boolean(statusFor(r)?.dirty)).length,
  );

  let filteredRepos = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    return repos.filter((repo) => {
      if (
        q &&
        !repo.name.toLowerCase().includes(q) &&
        !repo.path.toLowerCase().includes(q)
      ) {
        return false;
      }
      const st = statusFor(repo);
      if (activeFilter === "updates") {
        return (st?.behind ?? 0) > 0;
      }
      if (activeFilter === "dirty") {
        return Boolean(st?.dirty);
      }
      if (activeFilter === "local") {
        return st !== null && st.upstream === null && !st.error;
      }
      return true;
    });
  });

  function repoNameFor(repoId: string): string {
    return repos.find((r) => r.path === repoId)?.name ?? repoId;
  }
</script>

<section class="library-section" aria-label="Repository library">
  <div class="store-toolbar">
    <div class="title-block">
      <h2>Discover</h2>
      <p class="library-meta">
        <span>{repos.length} {repos.length === 1 ? "repo" : "repos"}</span>
        <span class="dot">·</span>
        <code>{rootPath}</code>
      </p>
    </div>

    <div class="toolbar-controls">
      {#if repos.length > 0}
        <label class="search-box">
          <svg
            width="14"
            height="14"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="2.2"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
          >
            <circle cx="11" cy="11" r="8" />
            <path d="m21 21-4.3-4.3" />
          </svg>
          <input
            type="search"
            placeholder="Search repositories"
            aria-label="Search repositories"
            value={searchQuery}
            oninput={(e) =>
              onSearchChange?.((e.currentTarget as HTMLInputElement).value)}
          />
        </label>
      {/if}

      <button
        type="button"
        class="pill-btn"
        disabled={scanning}
        onclick={onRefresh}
      >
        {scanning ? "Refreshing…" : "Refresh"}
      </button>
    </div>
  </div>

  {#if repos.length > 0}
    <div class="hero-banner">
      <div class="hero-copy">
        <span class="hero-kicker">LOCAL GIT STORE</span>
        <h3>
          {#if updatesCount > 0}
            {updatesCount}
            {updatesCount === 1 ? "repository has" : "repositories have"}
            updates
          {:else if dirtyCount > 0}
            {dirtyCount}
            {dirtyCount === 1 ? "repository has" : "repositories have"}
            uncommitted changes
          {:else}
            All repositories at a glance
          {/if}
        </h3>
        <p>
          Fetch remotes, fast-forward pull updates, or jump straight into Finder.
        </p>
      </div>

      <div class="hero-actions">
        <button
          type="button"
          class="hero-pill hero-pill-secondary"
          disabled={isBulkRunning}
          onclick={() =>
            selectedCount === repos.length
              ? onClearSelection?.()
              : onSelectAll?.()}
        >
          {selectedCount === repos.length ? "Clear selection" : "Select all"}
        </button>
        <button
          type="button"
          class="hero-pill hero-pill-secondary"
          disabled={isBulkRunning}
          onclick={() => onBulkAction?.("fetch")}
        >
          {selectedCount > 0 ? `Bulk fetch (${selectedCount})` : "Bulk fetch"}
        </button>
        <button
          type="button"
          class="hero-pill hero-pill-primary"
          disabled={isBulkRunning}
          onclick={() => onBulkAction?.("pull")}
        >
          {selectedCount > 0 ? `Bulk pull (${selectedCount})` : "Bulk pull"}
        </button>
        <button
          type="button"
          class="hero-pill hero-pill-secondary"
          disabled={isBulkRunning}
          onclick={() => onBulkAction?.("push")}
        >
          {selectedCount > 0 ? `Bulk push (${selectedCount})` : "Bulk push"}
        </button>
      </div>
    </div>

    <div class="filter-pills" role="tablist" aria-label="Filter repositories">
      {#each [
        { id: "all", label: "All" },
        { id: "updates", label: "Updates" },
        { id: "dirty", label: "Modified" },
        { id: "local", label: "Local Only" },
      ] as const as tab}
        <button
          type="button"
          role="tab"
          aria-selected={activeFilter === tab.id}
          class={activeFilter === tab.id
            ? "filter-pill filter-pill-active"
            : "filter-pill"}
          onclick={() => onFilterChange?.(tab.id)}
        >
          {tab.label}
        </button>
      {/each}
    </div>
  {/if}

  {#if bulkRun}
    <div
      class={bulkRun.state === "done"
        ? bulkFailedJobs.length === 0
          ? "bulk-banner bulk-banner-done"
          : "bulk-banner bulk-banner-warn"
        : "bulk-banner"}
      role="status"
    >
      {#if bulkRun.state === "running"}
        <strong>Running bulk {bulkRun.kind}…</strong>
        <span>{bulkDoneCount} / {bulkRun.jobs.length} done</span>
      {:else}
        <div class="bulk-header-row">
          <div>
            <strong>Bulk {bulkRun.kind} complete:</strong>
            <span>{bulkOkCount} succeeded, {bulkFailedJobs.length} failed</span>
          </div>
          <div class="bulk-header-actions">
            {#if bulkOkJobs.length > 0}
              <button
                type="button"
                class="store-pill store-pill-ghost"
                onclick={() => (showBulkDetails = !showBulkDetails)}
              >
                {showBulkDetails ? "Hide details" : "Show details"}
              </button>
            {/if}
            <button
              type="button"
              class="store-pill store-pill-ghost"
              onclick={() => onDismissBulkReport?.()}
            >
              Dismiss
            </button>
          </div>
        </div>
        {#if bulkFailedJobs.length > 0}
          <ul class="bulk-failures">
            {#each bulkFailedJobs as failed (failed.id)}
              <li class="bulk-failure-item">
                <span>
                  <strong>{repoNameFor(failed.repo_id)}:</strong>
                  {failed.message ?? failed.error_code ?? "Failed"}
                </span>
                <button
                  type="button"
                  class="store-pill"
                  onclick={() => onRetryBulkJob?.(failed.repo_id, bulkRun.kind)}
                >
                  Retry
                </button>
              </li>
            {/each}
          </ul>
        {/if}
        {#if showBulkDetails && bulkOkJobs.length > 0}
          <ul class="bulk-successes">
            {#each bulkOkJobs as okJob (okJob.id)}
              <li>
                <strong>{repoNameFor(okJob.repo_id)}:</strong>
                {ACTION_LABELS[okJob.kind].done}
              </li>
            {/each}
          </ul>
        {/if}
      {/if}
    </div>
  {/if}

  {#if scanning && repos.length === 0}
    <p class="scanning-note">Scanning library…</p>
  {:else if repos.length === 0}
    <div class="empty-library">
      <h3>No git repositories found in this folder</h3>
      <p>
        Add or clone a git repository into <code>{rootPath}</code>, then click
        Refresh.
      </p>
    </div>
  {:else if filteredRepos.length === 0}
    <div class="empty-library">
      <h3>No matching repositories</h3>
      <p>Try clearing your search or switching back to the All filter.</p>
    </div>
  {:else}
    <div class="card-grid">
      {#each filteredRepos as repo (repo.id)}
        {@const status = statusFor(repo)}
        {@const action = actions[repo.path] ?? repo.action ?? null}
        {@const isActionRunning = action?.state === "running"}
        {@const isActionQueued = action?.state === "queued"}
        {@const isStatusLoading = Boolean(loadingStatusPaths[repo.path])}
        {@const hasUpdates = (status?.behind ?? 0) > 0}
        <article
          class={selectedPaths[repo.path]
            ? "repo-card repo-card-selected"
            : "repo-card"}
        >
          <div class="card-top">
            <button
              type="button"
              class="card-open-trigger"
              onclick={() => onSelectRepo?.(repo)}
              aria-label={`Open ${repo.name} details`}
            >
              <div
                class="repo-icon"
                style={`background: ${gradientFor(repo.name)}`}
                aria-hidden="true"
              >
                {repo.name.slice(0, 1).toUpperCase()}
              </div>

              <div class="repo-title-wrap">
                <h3 class="repo-name">{repo.name}</h3>
                <p class="repo-path" title={repo.path}>
                  {#if status?.upstream}
                    {status.upstream}
                  {:else}
                    {repo.path}
                  {/if}
                </p>
              </div>
            </button>

            <input
              type="checkbox"
              class="repo-select"
              aria-label={`Select ${repo.name}`}
              checked={Boolean(selectedPaths[repo.path])}
              disabled={isBulkRunning}
              onchange={() => onToggleSelect?.(repo)}
            />
          </div>

          <div class="status-row">
            {#if isStatusLoading && !status}
              <span class="badge badge-neutral">Checking status…</span>
            {:else if status?.error}
              <span class="badge badge-error" title={status.error}>
                Status error: {status.error}
              </span>
            {:else if status}
              <span class="badge badge-branch">
                {status.branch ?? "unknown"}
              </span>

              {#if status.dirty}
                <span class="badge badge-warn">Dirty</span>
              {/if}

              {#if status.upstream === null}
                <span class="badge badge-neutral">No upstream</span>
              {:else if (status.ahead ?? 0) === 0 && (status.behind ?? 0) === 0 && !status.dirty}
                <span class="badge badge-ok">In sync</span>
              {/if}

              {#if (status.ahead ?? 0) > 0}
                <span class="badge badge-info">↑{status.ahead}</span>
              {/if}

              {#if (status.behind ?? 0) > 0}
                <span class="badge badge-warn">↓{status.behind}</span>
              {/if}
            {/if}
          </div>

          {#if action?.state === "error" && action.message}
            <p class="card-feedback card-feedback-error" role="status">
              {action.message}
            </p>
          {:else if action?.state === "queued"}
            <p class="card-feedback card-feedback-queued" role="status">
              Queued
            </p>
          {:else if action?.state === "ok"}
            <p class="card-feedback card-feedback-ok" role="status">
              {ACTION_LABELS[action.kind].done}
            </p>
          {/if}

          <div class="card-actions">
            <div class="git-actions">
              {#each ["fetch", "pull", "push"] as const as kind}
                <button
                  type="button"
                  class={kind === "pull" && hasUpdates
                    ? "store-pill store-pill-primary"
                    : "store-pill"}
                  disabled={isActionRunning || isActionQueued}
                  onclick={() => onAction?.(repo, kind)}
                >
                  {isActionRunning && action?.kind === kind
                    ? ACTION_LABELS[kind].busy
                    : ACTION_LABELS[kind].idle}
                </button>
              {/each}
            </div>
            <div class="open-actions">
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
          </div>
        </article>
      {/each}
    </div>
  {/if}
</section>

<style>
  .library-section {
    max-width: 1140px;
    margin: 0 auto;
  }

  .store-toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: space-between;
    gap: 1rem;
    margin-bottom: 1.25rem;
  }

  h2 {
    margin: 0;
    font-size: 1.85rem;
    font-weight: 750;
    letter-spacing: -0.025em;
  }

  .library-meta {
    margin: 0.2rem 0 0;
    font-size: 0.84rem;
    color: var(--muted);
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.45rem;
  }

  .toolbar-controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.6rem;
  }

  .search-box {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    padding: 0.42rem 0.75rem;
    border-radius: 999px;
    background: var(--surface);
    border: 1px solid var(--border);
    color: var(--muted);
    min-width: 220px;
  }

  .search-box:focus-within {
    border-color: var(--accent);
    color: var(--text);
  }

  .search-box input {
    border: none;
    outline: none;
    background: transparent;
    color: var(--text);
    font-size: 0.86rem;
    width: 100%;
  }

  .pill-btn {
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    border-radius: 999px;
    padding: 0.46rem 1rem;
    font-size: 0.85rem;
    font-weight: 600;
    cursor: pointer;
    transition: border-color 0.15s ease, background 0.15s ease;
  }

  .pill-btn:hover:not(:disabled) {
    border-color: var(--accent);
  }

  .pill-btn:disabled {
    opacity: 0.55;
    cursor: default;
  }

  .hero-banner {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 1.25rem;
    padding: 1.5rem 1.75rem;
    margin-bottom: 1.25rem;
    border-radius: 20px;
    background: linear-gradient(135deg, #0071e3 0%, #5e5ce6 100%);
    color: #ffffff;
    box-shadow: 0 12px 30px rgba(0, 113, 227, 0.22);
  }

  .hero-kicker {
    display: inline-block;
    font-size: 0.7rem;
    font-weight: 700;
    letter-spacing: 0.08em;
    opacity: 0.85;
    margin-bottom: 0.25rem;
  }

  .hero-copy h3 {
    margin: 0;
    font-size: 1.35rem;
    font-weight: 700;
    letter-spacing: -0.02em;
  }

  .hero-copy p {
    margin: 0.25rem 0 0;
    font-size: 0.9rem;
    opacity: 0.9;
  }

  .hero-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.55rem;
  }

  .hero-pill {
    border: none;
    border-radius: 999px;
    padding: 0.52rem 1.05rem;
    font-size: 0.84rem;
    font-weight: 600;
    cursor: pointer;
    transition: transform 0.12s ease, opacity 0.15s ease;
  }

  .hero-pill:hover:not(:disabled) {
    transform: translateY(-1px);
  }

  .hero-pill:disabled {
    opacity: 0.55;
    cursor: default;
  }

  .hero-pill-primary {
    background: #ffffff;
    color: #0071e3;
  }

  .hero-pill-secondary {
    background: rgba(255, 255, 255, 0.18);
    color: #ffffff;
    backdrop-filter: blur(8px);
  }

  .filter-pills {
    display: flex;
    flex-wrap: wrap;
    gap: 0.45rem;
    margin-bottom: 1.25rem;
  }

  .filter-pill {
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--muted);
    border-radius: 999px;
    padding: 0.36rem 0.9rem;
    font-size: 0.82rem;
    font-weight: 600;
    cursor: pointer;
  }

  .filter-pill-active {
    background: var(--text);
    border-color: var(--text);
    color: var(--surface);
  }

  .bulk-banner {
    margin-bottom: 1.25rem;
    padding: 0.9rem 1.15rem;
    border-radius: 14px;
    background: var(--surface);
    border: 1px solid var(--border);
    font-size: 0.9rem;
    box-shadow: var(--shadow-card);
  }

  .bulk-banner-done {
    border-color: rgba(40, 167, 69, 0.4);
  }

  .bulk-banner-warn {
    border-color: var(--danger-border);
  }

  .bulk-failures {
    margin: 0.6rem 0 0;
    padding-left: 1.2rem;
    font-size: 0.84rem;
    color: var(--danger-text);
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
  }

  .bulk-header-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.6rem;
  }

  .bulk-header-actions {
    display: flex;
    gap: 0.4rem;
  }

  .bulk-failure-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
  }

  .bulk-successes {
    margin: 0.6rem 0 0;
    padding-left: 1.2rem;
    font-size: 0.84rem;
    color: var(--ok-text);
  }

  .scanning-note {
    color: var(--muted);
    text-align: center;
    padding: 3rem 1rem;
  }

  .empty-library {
    padding: 3rem 1.5rem;
    text-align: center;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 18px;
    box-shadow: var(--shadow-card);
  }

  .empty-library h3 {
    margin: 0 0 0.5rem;
    font-size: 1.1rem;
  }

  .empty-library p {
    margin: 0;
    color: var(--muted);
    font-size: 0.92rem;
  }

  .card-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(290px, 1fr));
    gap: 1rem;
  }

  .repo-card {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 18px;
    padding: 1.15rem;
    display: flex;
    flex-direction: column;
    gap: 0.8rem;
    box-shadow: var(--shadow-card);
    transition: transform 0.16s ease, box-shadow 0.16s ease,
      border-color 0.16s ease;
  }

  .repo-card:hover {
    transform: translateY(-2px);
    box-shadow: var(--shadow-card-hover);
    border-color: var(--border-strong);
  }

  .repo-card-selected {
    border-color: var(--accent);
    box-shadow: 0 0 0 2px var(--accent-soft);
  }

  .card-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.55rem;
    min-width: 0;
  }

  .card-open-trigger {
    flex: 1;
    min-width: 0;
    border: none;
    background: transparent;
    padding: 0;
    margin: 0;
    color: inherit;
    text-align: left;
    display: flex;
    align-items: center;
    gap: 0.9rem;
    cursor: pointer;
  }

  .card-open-trigger:hover .repo-name {
    color: var(--accent);
  }

  .repo-icon {
    flex-shrink: 0;
    width: 54px;
    height: 54px;
    border-radius: 14px;
    display: grid;
    place-items: center;
    font-weight: 750;
    font-size: 1.35rem;
    color: #ffffff;
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.12);
  }

  .repo-title-wrap {
    flex: 1;
    min-width: 0;
  }

  .title-line {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
  }

  .repo-name {
    margin: 0;
    font-size: 1.02rem;
    font-weight: 650;
    letter-spacing: -0.01em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .repo-select {
    flex-shrink: 0;
    width: 16px;
    height: 16px;
    accent-color: var(--accent);
    cursor: pointer;
  }

  .repo-path {
    margin: 0.15rem 0 0;
    font-size: 0.78rem;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .status-row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    min-height: 1.5rem;
  }

  .badge {
    font-size: 0.73rem;
    font-weight: 600;
    padding: 0.18rem 0.55rem;
    border-radius: 999px;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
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

  .badge-error {
    background: var(--danger-bg);
    color: var(--danger-text);
  }

  .card-feedback {
    margin: 0;
    font-size: 0.78rem;
    padding: 0.42rem 0.65rem;
    border-radius: 10px;
    word-break: break-word;
  }

  .card-feedback-error {
    background: var(--danger-bg);
    border: 1px solid var(--danger-border);
    color: var(--danger-text);
  }

  .card-feedback-queued {
    background: var(--pill-bg);
    color: var(--muted);
  }

  .card-feedback-ok {
    background: var(--ok-bg);
    color: var(--ok-text);
  }

  .card-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.45rem;
    padding-top: 0.55rem;
    border-top: 1px solid var(--border);
  }

  .git-actions,
  .open-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
  }

  .store-pill {
    border: none;
    background: var(--pill-bg);
    color: var(--accent);
    border-radius: 999px;
    padding: 0.36rem 0.8rem;
    font-size: 0.78rem;
    font-weight: 700;
    cursor: pointer;
    transition: background 0.14s ease, color 0.14s ease;
  }

  .store-pill:hover:not(:disabled) {
    background: var(--pill-hover);
  }

  .store-pill:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .store-pill-primary {
    background: var(--accent);
    color: var(--accent-text);
  }

  .store-pill-primary:hover:not(:disabled) {
    background: var(--accent-hover);
  }

  .store-pill-ghost {
    background: transparent;
    color: var(--muted);
    border: 1px solid var(--border);
  }

  .store-pill-ghost:hover:not(:disabled) {
    color: var(--text);
    border-color: var(--border-strong);
    background: var(--pill-bg);
  }
</style>

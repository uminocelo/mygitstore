<script lang="ts">
  import type { RepoCard, RepoStatus } from "./library";

  interface Props {
    rootPath: string;
    repos: RepoCard[];
    statuses?: Record<string, RepoStatus>;
    loadingStatusPaths?: Record<string, boolean>;
    scanning?: boolean;
    onRefresh?: () => void;
    onOpenFolder?: (repo: RepoCard) => void;
  }

  let {
    rootPath,
    repos,
    statuses = {},
    loadingStatusPaths = {},
    scanning = false,
    onRefresh,
    onOpenFolder,
  }: Props = $props();
</script>

<section class="library-section" aria-label="Repository library">
  <div class="library-header">
    <div>
      <h2>Installed Repositories</h2>
      <p class="library-meta">
        <code>{rootPath}</code>
        <span class="dot">·</span>
        <span>{repos.length} {repos.length === 1 ? "repo" : "repos"}</span>
      </p>
    </div>

    <button
      type="button"
      class="refresh-btn"
      disabled={scanning}
      onclick={onRefresh}
    >
      {scanning ? "Refreshing…" : "Refresh"}
    </button>
  </div>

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
  {:else}
    <div class="card-grid">
      {#each repos as repo (repo.id)}
        {@const status = statuses[repo.path] ?? repo.status ?? null}
        {@const isStatusLoading = Boolean(loadingStatusPaths[repo.path])}
        <article class="repo-card">
          <div class="card-top">
            <div class="repo-icon" aria-hidden="true">
              {repo.name.slice(0, 1).toUpperCase()}
            </div>
            <div class="repo-title-wrap">
              <h3 class="repo-name">{repo.name}</h3>
              <p class="repo-path" title={repo.path}>{repo.path}</p>
            </div>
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

          <div class="card-actions">
            <button
              type="button"
              class="card-action-btn"
              onclick={() => onOpenFolder?.(repo)}
            >
              Open folder
            </button>
          </div>
        </article>
      {/each}
    </div>
  {/if}
</section>

<style>
  .library-section {
    max-width: 1080px;
    margin: 0 auto;
  }

  .library-header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    margin-bottom: 1.5rem;
  }

  h2 {
    margin: 0;
    font-size: 1.25rem;
    font-weight: 650;
  }

  .library-meta {
    margin: 0.25rem 0 0;
    font-size: 0.85rem;
    color: var(--muted);
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem;
  }

  .refresh-btn {
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    border-radius: 8px;
    padding: 0.5rem 0.95rem;
    font-size: 0.88rem;
    font-weight: 600;
    cursor: pointer;
  }

  .refresh-btn:hover:not(:disabled) {
    border-color: var(--accent);
  }

  .refresh-btn:disabled {
    opacity: 0.6;
    cursor: default;
  }

  .scanning-note {
    color: var(--muted);
    text-align: center;
    padding: 3rem 1rem;
  }

  .empty-library {
    padding: 2.5rem 1.5rem;
    text-align: center;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 12px;
  }

  .empty-library h3 {
    margin: 0 0 0.5rem;
    font-size: 1.05rem;
  }

  .empty-library p {
    margin: 0;
    color: var(--muted);
    font-size: 0.92rem;
  }

  .card-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
    gap: 1rem;
  }

  .repo-card {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 1.1rem;
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
    transition: border-color 0.15s ease;
  }

  .repo-card:hover {
    border-color: var(--accent);
  }

  .card-top {
    display: flex;
    align-items: center;
    gap: 0.85rem;
    min-width: 0;
  }

  .repo-icon {
    flex-shrink: 0;
    width: 42px;
    height: 42px;
    border-radius: 10px;
    display: grid;
    place-items: center;
    font-weight: 700;
    font-size: 1.1rem;
    background: color-mix(in srgb, var(--accent) 14%, transparent);
    color: var(--accent);
  }

  .repo-title-wrap {
    min-width: 0;
  }

  .repo-name {
    margin: 0;
    font-size: 1rem;
    font-weight: 650;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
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
    font-size: 0.74rem;
    font-weight: 600;
    padding: 0.15rem 0.5rem;
    border-radius: 999px;
    border: 1px solid var(--border);
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .badge-branch {
    background: color-mix(in srgb, var(--muted) 12%, transparent);
    color: var(--text);
  }

  .badge-ok {
    background: color-mix(in srgb, #1a7f37 14%, transparent);
    border-color: color-mix(in srgb, #1a7f37 35%, transparent);
    color: #1a7f37;
  }

  .badge-warn {
    background: color-mix(in srgb, #9a6700 14%, transparent);
    border-color: color-mix(in srgb, #9a6700 35%, transparent);
    color: #9a6700;
  }

  .badge-info {
    background: color-mix(in srgb, var(--accent) 14%, transparent);
    border-color: color-mix(in srgb, var(--accent) 35%, transparent);
    color: var(--accent);
  }

  .badge-neutral {
    background: transparent;
    color: var(--muted);
  }

  .badge-error {
    background: var(--danger-bg);
    border-color: var(--danger-border);
    color: var(--danger-text);
  }

  .card-actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
    padding-top: 0.25rem;
    border-top: 1px solid var(--border);
  }

  .card-action-btn {
    border: 1px solid var(--border);
    background: transparent;
    color: var(--text);
    border-radius: 6px;
    padding: 0.32rem 0.65rem;
    font-size: 0.78rem;
    font-weight: 500;
    cursor: pointer;
  }

  .card-action-btn:hover {
    border-color: var(--accent);
    color: var(--accent);
  }
</style>

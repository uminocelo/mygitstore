<script lang="ts">
  import type { RemoteRepo } from "./library";

  interface Props {
    owner: string;
    accounts?: string[];
    repos: RemoteRepo[];
    loading?: boolean;
    error?: string | null;
    cloningNames?: Record<string, boolean>;
    onLoad?: (owner?: string) => void;
    onClone?: (repo: RemoteRepo) => void;
    onOpenSettings?: () => void;
  }

  let {
    owner,
    accounts = [],
    repos,
    loading = false,
    error = null,
    cloningNames = {},
    onLoad,
    onClone,
    onOpenSettings,
  }: Props = $props();

  let selectedAccount = $state<string>("all");
  let searchQuery = $state("");
  let showInstalled = $state(false);

  const ICON_GRADIENTS = [
    "linear-gradient(135deg, #0a84ff, #5e5ce6)",
    "linear-gradient(135deg, #30d158, #00c7be)",
    "linear-gradient(135deg, #ff9f0a, #ff375f)",
    "linear-gradient(135deg, #bf5af2, #5e5ce6)",
    "linear-gradient(135deg, #64d2ff, #0a84ff)",
  ];

  function gradientFor(name: string): string {
    let hash = 0;
    for (let i = 0; i < name.length; i += 1) {
      hash = (hash * 31 + name.charCodeAt(i)) >>> 0;
    }
    return ICON_GRADIENTS[hash % ICON_GRADIENTS.length];
  }

  let notDownloadedCount = $derived(
    repos.filter((r) => !r.already_cloned).length,
  );

  let visibleRepos = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    return repos.filter((repo) => {
      if (!showInstalled && repo.already_cloned) {
        return false;
      }
      if (
        selectedAccount !== "all" &&
        !repo.full_name.toLowerCase().startsWith(`${selectedAccount.toLowerCase()}/`)
      ) {
        return false;
      }
      if (
        q &&
        !repo.name.toLowerCase().includes(q) &&
        !(repo.description ?? "").toLowerCase().includes(q)
      ) {
        return false;
      }
      return true;
    });
  });
</script>

<section class="remote-section" aria-label="Available on GitHub">
  <div class="store-toolbar">
    <div>
      <h2>Available on GitHub</h2>
      <p class="subtitle">
        Catalog for <strong>{owner || "your accounts"}</strong> ·
        {notDownloadedCount} not downloaded yet
      </p>
    </div>

    <div class="toolbar-actions">
      <button
        type="button"
        class="pill-btn"
        onclick={onOpenSettings}
      >
        Manage accounts
      </button>
      <button
        type="button"
        class="pill-btn"
        disabled={loading}
        onclick={() => onLoad?.(selectedAccount === "all" ? undefined : selectedAccount)}
      >
        {loading ? "Refreshing…" : "Refresh"}
      </button>
    </div>
  </div>

  {#if accounts.length > 0}
    <div class="account-tabs" role="tablist" aria-label="GitHub account filter">
      <button
        type="button"
        role="tab"
        aria-selected={selectedAccount === "all"}
        class={selectedAccount === "all"
          ? "account-tab account-tab-active"
          : "account-tab"}
        onclick={() => (selectedAccount = "all")}
      >
        All ({accounts.length})
      </button>
      {#each accounts as account (account)}
        <button
          type="button"
          role="tab"
          aria-selected={selectedAccount === account}
          class={selectedAccount === account
            ? "account-tab account-tab-active"
            : "account-tab"}
          onclick={() => (selectedAccount = account)}
        >
          {account}
        </button>
      {/each}
    </div>
  {/if}

  <div class="controls-row">
    <input
      type="search"
      class="search-input"
      aria-label="Search GitHub repositories"
      placeholder="Filter remote repositories…"
      bind:value={searchQuery}
    />
    <label class="toggle-installed">
      <input type="checkbox" bind:checked={showInstalled} />
      <span>Show already cloned</span>
    </label>
  </div>

  {#if error}
    <div class="error-banner" role="alert">
      <strong>GitHub:</strong>
      <span>{error}</span>
    </div>
  {/if}

  {#if loading && repos.length === 0}
    <p class="empty-note">Fetching repositories from GitHub…</p>
  {:else if visibleRepos.length === 0}
    <div class="empty-card">
      <h3>No uncloned repositories found</h3>
      <p>
        Every listed repository for <strong>{owner || "this account"}</strong>
        is already cloned locally, or add more GitHub accounts in Settings.
      </p>
    </div>
  {:else}
    <div class="card-grid">
      {#each visibleRepos as repo (repo.full_name)}
        <article class="repo-card">
          <div class="card-top">
            <div
              class="repo-icon"
              style={`background: ${gradientFor(repo.name)}`}
              aria-hidden="true"
            >
              {repo.name.slice(0, 1).toUpperCase()}
            </div>
            <div class="repo-title-wrap">
              <h3>{repo.name}</h3>
              <p class="repo-full">{repo.full_name}</p>
            </div>
            <span class="badge">
              {repo.is_private ? "Private" : "Public"}
            </span>
          </div>

          <p class="repo-desc">
            {repo.description ?? "No description provided."}
          </p>

          <div class="card-footer">
            {#if repo.already_cloned}
              <span class="installed-pill">Installed</span>
            {:else}
              <button
                type="button"
                class="get-pill"
                disabled={Boolean(cloningNames[repo.name])}
                onclick={() => onClone?.(repo)}
              >
                {cloningNames[repo.name] ? "Cloning…" : "Get"}
              </button>
            {/if}
          </div>
        </article>
      {/each}
    </div>
  {/if}
</section>

<style>
  .remote-section {
    max-width: 1140px;
    margin: 0 auto;
  }

  .store-toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: space-between;
    gap: 1rem;
    margin-bottom: 1rem;
  }

  h2 {
    margin: 0;
    font-size: 1.85rem;
    font-weight: 750;
    letter-spacing: -0.025em;
  }

  .subtitle {
    margin: 0.2rem 0 0;
    font-size: 0.86rem;
    color: var(--muted);
  }

  .toolbar-actions {
    display: flex;
    gap: 0.5rem;
    align-items: center;
  }

  .search-input {
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    border-radius: 999px;
    padding: 0.45rem 0.9rem;
    font-size: 0.86rem;
  }

  .pill-btn {
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    border-radius: 999px;
    padding: 0.45rem 1rem;
    font-size: 0.85rem;
    font-weight: 600;
    cursor: pointer;
  }

  .account-tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    margin-bottom: 0.9rem;
  }

  .account-tab {
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--muted);
    border-radius: 999px;
    padding: 0.32rem 0.85rem;
    font-size: 0.8rem;
    font-weight: 600;
    cursor: pointer;
  }

  .account-tab-active {
    background: var(--text);
    border-color: var(--text);
    color: var(--surface);
  }

  .controls-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    margin-bottom: 1.25rem;
  }

  .search-input {
    min-width: 240px;
  }

  .toggle-installed {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    font-size: 0.84rem;
    color: var(--muted);
    cursor: pointer;
  }

  .error-banner {
    margin-bottom: 1.25rem;
    padding: 0.9rem 1.15rem;
    border-radius: 14px;
    background: var(--danger-bg);
    border: 1px solid var(--danger-border);
    color: var(--danger-text);
  }

  .empty-note {
    text-align: center;
    color: var(--muted);
    padding: 3rem 1rem;
  }

  .empty-card {
    padding: 3rem 1.5rem;
    text-align: center;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 18px;
    box-shadow: var(--shadow-card);
  }

  .empty-card h3 {
    margin: 0 0 0.45rem;
  }

  .empty-card p {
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
    gap: 0.75rem;
    box-shadow: var(--shadow-card);
  }

  .card-top {
    display: flex;
    align-items: center;
    gap: 0.85rem;
    min-width: 0;
  }

  .repo-icon {
    width: 48px;
    height: 48px;
    border-radius: 12px;
    display: grid;
    place-items: center;
    color: #ffffff;
    font-weight: 750;
    font-size: 1.2rem;
    flex-shrink: 0;
  }

  .repo-title-wrap {
    flex: 1;
    min-width: 0;
  }

  .repo-title-wrap h3 {
    margin: 0;
    font-size: 1rem;
    font-weight: 650;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .repo-full {
    margin: 0.1rem 0 0;
    font-size: 0.76rem;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .badge {
    font-size: 0.72rem;
    font-weight: 600;
    padding: 0.16rem 0.5rem;
    border-radius: 999px;
    background: var(--pill-bg);
    color: var(--muted);
  }

  .repo-desc {
    margin: 0;
    font-size: 0.84rem;
    color: var(--muted);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    min-height: 2.4em;
  }

  .card-footer {
    display: flex;
    justify-content: flex-end;
    padding-top: 0.4rem;
    border-top: 1px solid var(--border);
  }

  .get-pill {
    border: none;
    border-radius: 999px;
    padding: 0.38rem 1.1rem;
    font-size: 0.82rem;
    font-weight: 700;
    background: var(--accent);
    color: var(--accent-text);
    cursor: pointer;
  }

  .get-pill:disabled {
    opacity: 0.6;
    cursor: default;
  }

  .installed-pill {
    font-size: 0.78rem;
    font-weight: 700;
    padding: 0.3rem 0.8rem;
    border-radius: 999px;
    background: var(--pill-bg);
    color: var(--muted);
  }
</style>

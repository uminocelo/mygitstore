<script lang="ts">
  interface Props {
    preferredEditor?: string | null;
    preferredTerminal?: string | null;
    autoSyncEnabled?: boolean;
    autoSyncIntervalMins?: number;
    keepInTray?: boolean;
    launchAgentEnabled?: boolean;
    githubAccounts?: string[];
    saving?: boolean;
    onSave?: (settings: {
      preferredEditor: string | null;
      preferredTerminal: string | null;
      autoSyncEnabled: boolean;
      autoSyncIntervalMins: number;
      keepInTray: boolean;
      launchAgentEnabled: boolean;
      githubAccounts: string[];
    }) => void;
    onClose?: () => void;
  }

  const EDITOR_PRESETS = [
    { value: "auto", label: "Auto-detect (Cursor, VS Code, Zed)" },
    { value: "cursor", label: "Cursor" },
    { value: "vscode", label: "Visual Studio Code" },
    { value: "zed", label: "Zed" },
    { value: "sublime", label: "Sublime Text" },
    { value: "windsurf", label: "Windsurf" },
    { value: "custom", label: "Custom command / app…" },
  ];

  const TERMINAL_PRESETS = [
    { value: "auto", label: "Default (macOS Terminal)" },
    { value: "terminal", label: "Terminal" },
    { value: "iterm", label: "iTerm" },
    { value: "warp", label: "Warp" },
    { value: "ghostty", label: "Ghostty" },
    { value: "alacritty", label: "Alacritty" },
    { value: "kitty", label: "Kitty" },
    { value: "custom", label: "Custom command / app…" },
  ];

  let {
    preferredEditor = null,
    preferredTerminal = null,
    autoSyncEnabled = true,
    autoSyncIntervalMins = 15,
    keepInTray = true,
    launchAgentEnabled = false,
    githubAccounts = [],
    saving = false,
    onSave,
    onClose,
  }: Props = $props();

  const KNOWN_EDITORS = new Set(
    EDITOR_PRESETS.filter((p) => p.value !== "custom").map((p) => p.value),
  );
  const KNOWN_TERMINALS = new Set(
    TERMINAL_PRESETS.filter((p) => p.value !== "custom").map((p) => p.value),
  );

  function initEditorChoice(val: string | null): string {
    if (!val) return "auto";
    return KNOWN_EDITORS.has(val) ? val : "custom";
  }

  function initTerminalChoice(val: string | null): string {
    if (!val) return "auto";
    return KNOWN_TERMINALS.has(val) ? val : "custom";
  }

  let editorChoice = $state(initEditorChoice(preferredEditor));
  let customEditor = $state(
    preferredEditor && !KNOWN_EDITORS.has(preferredEditor)
      ? preferredEditor
      : "",
  );
  let terminalChoice = $state(initTerminalChoice(preferredTerminal));
  let customTerminal = $state(
    preferredTerminal && !KNOWN_TERMINALS.has(preferredTerminal)
      ? preferredTerminal
      : "",
  );
  let syncEnabled = $state(autoSyncEnabled);
  let syncInterval = $state(String(autoSyncIntervalMins));
  let trayEnabled = $state(keepInTray);
  let launchAgent = $state(launchAgentEnabled);
  let accounts = $state<string[]>([...githubAccounts]);
  let newAccountInput = $state("");

  function handleAddAccount() {
    const trimmed = newAccountInput.trim();
    if (!trimmed) return;
    if (!accounts.some((a) => a.toLowerCase() === trimmed.toLowerCase())) {
      accounts = [...accounts, trimmed];
    }
    newAccountInput = "";
  }

  function handleRemoveAccount(target: string) {
    accounts = accounts.filter((a) => a !== target);
  }

  function handleSubmit(e: Event) {
    e.preventDefault();
    const resolvedEditor =
      editorChoice === "custom"
        ? customEditor.trim() || null
        : editorChoice === "auto"
          ? null
          : editorChoice;
    const resolvedTerminal =
      terminalChoice === "custom"
        ? customTerminal.trim() || null
        : terminalChoice === "auto"
          ? null
          : terminalChoice;
    onSave?.({
      preferredEditor: resolvedEditor,
      preferredTerminal: resolvedTerminal,
      autoSyncEnabled: syncEnabled,
      autoSyncIntervalMins: Number(syncInterval) || 15,
      keepInTray: trayEnabled,
      launchAgentEnabled: launchAgent,
      githubAccounts: accounts,
    });
  }
</script>

<div class="modal-backdrop" role="presentation">
  <div
    class="settings-modal"
    role="dialog"
    aria-modal="true"
    aria-labelledby="settings-modal-title"
  >
    <h3 id="settings-modal-title">Settings</h3>
    <p class="modal-subtitle">
      Choose your preferred code editor and terminal for opening repositories.
    </p>

    <form onsubmit={handleSubmit}>
      <div class="field-group">
        <label for="preferred-editor-select">Code Editor</label>
        <select
          id="preferred-editor-select"
          bind:value={editorChoice}
          disabled={saving}
        >
          {#each EDITOR_PRESETS as option (option.value)}
            <option value={option.value}>{option.label}</option>
          {/each}
        </select>

        {#if editorChoice === "custom"}
          <input
            type="text"
            class="custom-input"
            aria-label="Custom editor command"
            placeholder="e.g. WebStorm or nvim"
            bind:value={customEditor}
            disabled={saving}
          />
        {/if}
      </div>

      <div class="field-group">
        <label for="preferred-terminal-select">Terminal</label>
        <select
          id="preferred-terminal-select"
          bind:value={terminalChoice}
          disabled={saving}
        >
          {#each TERMINAL_PRESETS as option (option.value)}
            <option value={option.value}>{option.label}</option>
          {/each}
        </select>

        {#if terminalChoice === "custom"}
          <input
            type="text"
            class="custom-input"
            aria-label="Custom terminal command"
            placeholder="e.g. WezTerm"
            bind:value={customTerminal}
            disabled={saving}
          />
        {/if}
      </div>

      <div class="daemon-section">
        <h4>Background Daemon & Auto-Sync</h4>

        <label class="toggle-row">
          <input type="checkbox" bind:checked={syncEnabled} disabled={saving} />
          <span>Periodic auto-fetch across all workspaces</span>
        </label>

        <div class="field-group">
          <label for="sync-interval-select">Auto-sync interval</label>
          <select
            id="sync-interval-select"
            bind:value={syncInterval}
            disabled={saving || !syncEnabled}
          >
            <option value="5">Every 5 minutes</option>
            <option value="15">Every 15 minutes</option>
            <option value="30">Every 30 minutes</option>
          </select>
        </div>

        <label class="toggle-row">
          <input type="checkbox" bind:checked={trayEnabled} disabled={saving} />
          <span>Keep running in menu bar when window closes</span>
        </label>

        <label class="toggle-row">
          <input type="checkbox" bind:checked={launchAgent} disabled={saving} />
          <span>Run macOS LaunchAgent when app is closed</span>
        </label>
      </div>

      <div class="daemon-section">
        <h4>GitHub Accounts & Orgs</h4>
        <div class="account-input-row">
          <input
            type="text"
            class="custom-input account-input"
            aria-label="GitHub user or organization"
            placeholder="Add GitHub user or org (e.g. uminocelo)"
            bind:value={newAccountInput}
            disabled={saving}
            onkeydown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                handleAddAccount();
              }
            }}
          />
          <button
            type="button"
            class="modal-btn"
            disabled={saving || !newAccountInput.trim()}
            onclick={handleAddAccount}
          >
            Add
          </button>
        </div>

        {#if accounts.length > 0}
          <div class="account-chips" role="list" aria-label="Configured GitHub accounts">
            {#each accounts as account (account)}
              <span class="account-chip" role="listitem">
                <span>{account}</span>
                <button
                  type="button"
                  class="chip-remove"
                  aria-label={`Remove ${account}`}
                  disabled={saving}
                  onclick={() => handleRemoveAccount(account)}
                >
                  ×
                </button>
              </span>
            {/each}
          </div>
        {/if}
      </div>

      <div class="modal-actions">
        <button
          type="button"
          class="modal-btn"
          disabled={saving}
          onclick={onClose}
        >
          Cancel
        </button>
        <button
          type="submit"
          class="modal-btn modal-btn-primary"
          disabled={saving}
        >
          {saving ? "Saving…" : "Save settings"}
        </button>
      </div>
    </form>
  </div>
</div>

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.45);
    display: grid;
    place-items: center;
    padding: 1rem;
    z-index: 60;
  }

  .settings-modal {
    width: 100%;
    max-width: 440px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 18px;
    padding: 1.5rem;
    box-shadow: var(--shadow-card-hover);
  }

  h3 {
    margin: 0 0 0.35rem;
    font-size: 1.2rem;
    font-weight: 700;
  }

  .modal-subtitle {
    margin: 0 0 1.25rem;
    color: var(--muted);
    font-size: 0.88rem;
  }

  .field-group {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    margin-bottom: 1.1rem;
  }

  label {
    font-size: 0.82rem;
    font-weight: 650;
    color: var(--text);
  }

  select,
  .custom-input {
    border: 1px solid var(--border);
    background: var(--bg);
    color: var(--text);
    border-radius: 10px;
    padding: 0.55rem 0.75rem;
    font-size: 0.9rem;
    font-family: inherit;
  }

  select:focus,
  .custom-input:focus {
    outline: none;
    border-color: var(--accent);
  }

  .modal-actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.55rem;
    margin-top: 1.35rem;
  }

  .modal-btn {
    border: 1px solid var(--border);
    background: var(--pill-bg);
    color: var(--text);
    border-radius: 999px;
    padding: 0.5rem 1.05rem;
    font-size: 0.85rem;
    font-weight: 600;
    cursor: pointer;
  }

  .modal-btn-primary {
    border: none;
    background: var(--accent);
    color: var(--accent-text);
  }

  .modal-btn:disabled {
    opacity: 0.6;
    cursor: default;
  }

  .daemon-section {
    margin-top: 1.25rem;
    padding-top: 1rem;
    border-top: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: 0.7rem;
  }

  .daemon-section h4 {
    margin: 0;
    font-size: 0.84rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--muted);
  }

  .toggle-row {
    display: flex;
    align-items: center;
    gap: 0.55rem;
    font-size: 0.86rem;
    font-weight: 500;
    cursor: pointer;
  }

  .toggle-row input {
    accent-color: var(--accent);
    width: 15px;
    height: 15px;
  }

  .account-input-row {
    display: flex;
    gap: 0.45rem;
  }

  .account-input {
    flex: 1;
    min-width: 0;
  }

  .account-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
  }

  .account-chip {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    padding: 0.25rem 0.65rem;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent);
    font-size: 0.8rem;
    font-weight: 600;
  }

  .chip-remove {
    border: none;
    background: transparent;
    color: inherit;
    font-size: 0.95rem;
    line-height: 1;
    padding: 0;
    cursor: pointer;
  }
</style>

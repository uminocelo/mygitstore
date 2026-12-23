<script lang="ts">
  import MyGitStoreLogo from "./MyGitStoreLogo.svelte";

  interface Props {
    onChooseFolder?: () => void;
    onImportParent?: () => void;
    busy?: boolean;
    statusMessage?: string | null;
  }

  let {
    onChooseFolder,
    onImportParent,
    busy = false,
    statusMessage = null,
  }: Props = $props();
</script>

<section class="empty-state" aria-labelledby="onboarding-title">
  <div class="store-emblem" aria-hidden="true">
    <MyGitStoreLogo size={72} />
  </div>

  <p class="eyebrow">Welcome to MyGitStore</p>
  <h2 id="onboarding-title">Choose your library folder</h2>
  <p class="subtitle">
    Point MyGitStore to the directory where your local git repositories live
    (such as <code>Documents/Github</code>) to browse, check updates, and sync
    them from one App Store–style shelf.
  </p>

  <div class="cta-row">
    <button
      type="button"
      class="primary-pill"
      disabled={busy}
      onclick={onChooseFolder}
    >
      {busy ? "Choosing folder…" : "Choose folder"}
    </button>
    {#if onImportParent}
      <button
        type="button"
        class="secondary-pill"
        disabled={busy}
        onclick={onImportParent}
      >
        Import subfolders as profiles
      </button>
    {/if}
  </div>

  {#if statusMessage}
    <p class="status-note" role="status">{statusMessage}</p>
  {/if}
</section>

<style>
  .empty-state {
    max-width: 520px;
    margin: 4.5rem auto;
    padding: 3rem 2.5rem;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 22px;
    box-shadow: var(--shadow-card);
    text-align: center;
  }

  .store-emblem {
    width: 72px;
    height: 72px;
    margin: 0 auto 1.35rem;
    display: grid;
    place-items: center;
  }

  .eyebrow {
    margin: 0 0 0.35rem;
    font-size: 0.78rem;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--accent);
  }

  h2 {
    margin: 0 0 0.7rem;
    font-size: 1.55rem;
    font-weight: 700;
    letter-spacing: -0.02em;
  }

  .subtitle {
    margin: 0 0 1.75rem;
    color: var(--muted);
    font-size: 0.96rem;
  }

  code {
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas,
      monospace;
    font-size: 0.88em;
    padding: 0.12rem 0.4rem;
    border-radius: 6px;
    background: var(--pill-bg);
  }

  .cta-row {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 0.65rem;
  }

  .primary-pill {
    appearance: none;
    border: none;
    border-radius: 999px;
    padding: 0.72rem 1.6rem;
    font-size: 0.95rem;
    font-weight: 600;
    cursor: pointer;
    background: var(--accent);
    color: var(--accent-text);
    transition: background 0.15s ease, transform 0.12s ease;
  }

  .primary-pill:hover:not(:disabled) {
    background: var(--accent-hover);
    transform: translateY(-1px);
  }

  .primary-pill:disabled,
  .secondary-pill:disabled {
    opacity: 0.6;
    cursor: default;
  }

  .secondary-pill {
    appearance: none;
    border: 1px solid var(--border);
    border-radius: 999px;
    padding: 0.72rem 1.3rem;
    font-size: 0.92rem;
    font-weight: 600;
    cursor: pointer;
    background: var(--pill-bg);
    color: var(--text);
  }

  .secondary-pill:hover:not(:disabled) {
    background: var(--pill-hover);
  }

  .status-note {
    margin: 1rem 0 0;
    font-size: 0.85rem;
    color: var(--muted);
  }
</style>

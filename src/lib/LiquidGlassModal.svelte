<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    open: boolean;
    title: string;
    subtitle?: string;
    wide?: boolean;
    onClose: () => void;
    children: Snippet;
  }

  let {
    open,
    title,
    subtitle,
    wide = false,
    onClose,
    children,
  }: Props = $props();

  function handleWindowKeydown(event: KeyboardEvent) {
    if (open && event.key === "Escape") {
      event.preventDefault();
      onClose();
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

{#if open}
  <div
    class="glass-backdrop"
    role="presentation"
    onclick={(e) => {
      if (e.target === e.currentTarget) onClose();
    }}
  >
    <div
      class={wide ? "glass-modal glass-modal-wide" : "glass-modal"}
      role="dialog"
      aria-modal="true"
      aria-label={title}
    >
      <header class="glass-header">
        <div class="glass-title-group">
          <h3>{title}</h3>
          {#if subtitle}
            <span class="glass-subtitle">{subtitle}</span>
          {/if}
        </div>
        <button
          type="button"
          class="glass-close"
          aria-label={`Close ${title}`}
          onclick={onClose}
        >
          ✕
        </button>
      </header>

      <div class="glass-body">
        {@render children()}
      </div>
    </div>
  </div>
{/if}

<style>
  .glass-backdrop {
    position: fixed;
    inset: 0;
    z-index: 60;
    display: grid;
    place-items: center;
    padding: 1.5rem;
    background: rgba(12, 16, 26, 0.34);
    backdrop-filter: blur(10px) saturate(140%);
    -webkit-backdrop-filter: blur(10px) saturate(140%);
  }

  .glass-modal {
    width: min(720px, 94vw);
    max-height: 84vh;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    border-radius: 22px;
    background: color-mix(in srgb, var(--surface) 74%, transparent);
    backdrop-filter: blur(32px) saturate(190%);
    -webkit-backdrop-filter: blur(32px) saturate(190%);
    border: 1px solid rgba(255, 255, 255, 0.38);
    box-shadow:
      0 28px 70px rgba(0, 0, 0, 0.28),
      inset 0 1px 0 rgba(255, 255, 255, 0.55),
      inset 0 -1px 0 rgba(255, 255, 255, 0.14);
  }

  .glass-modal-wide {
    width: min(920px, 95vw);
  }

  .glass-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    padding: 0.95rem 1.25rem;
    border-bottom: 1px solid color-mix(in srgb, var(--border) 70%, transparent);
    background: color-mix(in srgb, var(--surface) 48%, transparent);
  }

  .glass-title-group {
    display: flex;
    align-items: baseline;
    gap: 0.6rem;
    min-width: 0;
  }

  .glass-title-group h3 {
    margin: 0;
    font-size: 1.02rem;
    font-weight: 700;
  }

  .glass-subtitle {
    font-size: 0.8rem;
    font-weight: 600;
    color: var(--muted);
  }

  .glass-close {
    width: 30px;
    height: 30px;
    border-radius: 999px;
    border: 1px solid color-mix(in srgb, var(--border) 80%, transparent);
    background: color-mix(in srgb, var(--surface) 60%, transparent);
    color: var(--ink);
    font-size: 0.85rem;
    font-weight: 700;
    display: grid;
    place-items: center;
    cursor: pointer;
    flex-shrink: 0;
    transition:
      transform 120ms ease,
      background 120ms ease;
  }

  .glass-close:hover {
    background: var(--surface);
    transform: scale(1.05);
  }

  .glass-body {
    overflow-y: auto;
    padding: 1rem 1.25rem 1.25rem;
    flex: 1;
    min-height: 0;
  }

  @media (prefers-color-scheme: dark) {
    .glass-modal {
      border-color: rgba(255, 255, 255, 0.18);
      box-shadow:
        0 28px 70px rgba(0, 0, 0, 0.52),
        inset 0 1px 0 rgba(255, 255, 255, 0.2),
        inset 0 -1px 0 rgba(255, 255, 255, 0.06);
    }
  }
</style>

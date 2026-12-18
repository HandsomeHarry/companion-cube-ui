<script lang="ts">
  import type { VaultItem } from '$lib/types';

  export let items: VaultItem[];
  export let onRemove: (id: number) => void;

  function relativeDate(ts: number): string {
    const d = new Date(ts);
    const diffDays = Math.floor((Date.now() - ts) / (1000 * 60 * 60 * 24));
    if (diffDays === 0) return `Today, ${d.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })}`;
    if (diffDays === 1) return 'Yesterday';
    return d.toLocaleDateString();
  }

  // Only open http(s) links; captured URLs are untrusted.
  function safeUrl(url: string | null): string | null {
    return url && /^https?:\/\//i.test(url) ? url : null;
  }
</script>

<table class="vault-table">
  <thead>
    <tr>
      <th>Saved for later</th>
      <th>App</th>
      <th>Added</th>
      <th></th>
    </tr>
  </thead>
  <tbody>
    {#each items as item (item.id)}
      <tr class="row">
        <td class="row__what">
          {#if safeUrl(item.url)}
            <a href={safeUrl(item.url)} target="_blank" rel="noopener noreferrer">{item.title ?? item.url}</a>
          {:else}
            {item.title ?? item.app}
          {/if}
        </td>
        <td class="row__app">{item.app}</td>
        <td class="row__added">{relativeDate(item.ts)}</td>
        <td class="row__actions">
          <button class="row__remove" aria-label="Remove from Vault" title="Done with it" on:click={() => onRemove(item.id)}>✓</button>
        </td>
      </tr>
    {/each}
  </tbody>
</table>

<style>
  .vault-table {
    width: 100%;
    border-collapse: collapse;
  }

  .vault-table th {
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--ink-soft);
    text-align: left;
    padding: 8px 12px;
    border-bottom: 1px solid var(--divider);
  }

  .vault-table th:last-child {
    width: 48px;
  }

  .row td {
    padding: 12px;
    border-bottom: 1px solid var(--divider);
    font-size: 14px;
    vertical-align: middle;
  }

  .row:hover td {
    background: var(--row-hover);
  }

  .row__what {
    color: var(--ink);
    overflow-wrap: anywhere;
  }

  .row__what a {
    color: var(--ink);
  }

  .row__app {
    color: var(--ink-soft);
    font-size: 13px;
  }

  .row__added {
    color: var(--ink-faint);
    font-size: 13px;
    white-space: nowrap;
  }

  .row__remove {
    width: 28px;
    height: 28px;
    border-radius: 6px;
    display: grid;
    place-items: center;
    color: var(--ink-faint);
    opacity: 0;
    transition: all var(--t-fast) var(--ease);
  }

  .row:hover .row__remove {
    opacity: 1;
  }

  .row__remove:hover {
    background: var(--paper-panel);
    color: var(--brand-orange);
  }
</style>

<script lang="ts">
  import { goto } from '$app/navigation';
  import { resolve } from '$app/paths';
  import { onMount } from 'svelte';
  import ClipGrid from '#lib/components/ClipGrid.svelte';
  import { workflow, saveWorkflow } from '#lib/workflow.svelte.js';

  let selected = $derived(new Set(workflow.selected));

  onMount(() => {
    if (workflow.clips === null) void goto(resolve('/'), { replaceState: true });
  });

  function toggle(id: string) {
    workflow.selected = selected.has(id)
      ? workflow.selected.filter((item) => item !== id)
      : [...workflow.selected, id];
    workflow.jobId = null;
    saveWorkflow();
  }
</script>

{#if workflow.clips !== null}
  <div
    class="sticky top-0 z-10 mb-5 flex flex-wrap items-center justify-between gap-3 border-b border-base-300 bg-base-200 py-3"
  >
    <div>
      <a class="btn -ml-3 btn-ghost btn-sm" href={resolve('/')}>← Filters</a>
      <h2 class="text-xl font-bold">
        Clip pool <span class="text-sm font-normal text-base-content/70"
          >({workflow.clips.length})</span
        >
      </h2>
    </div>
    <div class="flex flex-wrap items-center gap-3">
      <span class="text-sm text-base-content/70" role="status"
        >{selected.size} selected{selected.size < 2 ? ' (choose at least 2)' : ''}</span
      >
      <button
        class="btn btn-neutral"
        disabled={selected.size < 2}
        onclick={() => goto(resolve('/edit'))}
      >
        Open editor
      </button>
    </div>
  </div>
  {#if workflow.clips.length}
    <ClipGrid clips={workflow.clips} {selected} {toggle} />
  {:else}
    <div class="card bg-base-100 p-10 text-center text-base-content/70 card-border">
      No clips found. Try changing your filters.
    </div>
  {/if}
{/if}

<script lang="ts">
  import { goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { api } from "#lib/api.js";
  import ClipGrid from "#lib/components/ClipGrid.svelte";
  import FilterForm from "#lib/components/FilterForm.svelte";
  import type { ClipSearch } from "#lib/types.js";
  import { saveWorkflow, selectedClips, workflow } from "#lib/workflow.svelte.js";

  let loading = $state(false);
  let error = $state<string | null>(null);
  let showSelected = $state(false);
  let selected = $derived(new Set(workflow.selected));
  let chosen = $derived(selectedClips());
  let visibleClips = $derived(showSelected ? chosen : workflow.clips);

  async function search(filters: ClipSearch) {
    loading = true;
    error = null;
    showSelected = false;
    try {
      const clips = await api.pool(filters);
      const results = new Set(clips.map((clip) => clip.id));
      workflow.retainedClips = selectedClips().filter((clip) => !results.has(clip.id));
      workflow.clips = clips;
      workflow.search = filters;
      saveWorkflow();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      loading = false;
    }
  }

  function toggle(id: string) {
    if (selected.has(id)) {
      workflow.selected = workflow.selected.filter((item) => item !== id);
      workflow.retainedClips = workflow.retainedClips.filter((clip) => clip.id !== id);
    } else {
      workflow.selected = [...workflow.selected, id];
    }
    workflow.jobId = null;
    saveWorkflow();
  }
</script>

<FilterForm initial={workflow.search} {loading} onSearch={search} />

{#if error}
  <div class="alert alert-error mb-4" role="alert">{error}</div>
{/if}

<div
  class="border-base-300 bg-base-200 sticky top-0 z-10 mb-4 flex flex-wrap items-center justify-between gap-3 border-b py-3"
>
  <h2 class="text-lg font-bold">
    <span role="status">
      {#if loading}
        <span class="loading loading-spinner loading-sm align-middle" aria-hidden="true"></span>
        Searching…
      {:else if showSelected}
        Selected clips
      {:else}
        Results{workflow.clips === null ? "" : ` (${workflow.clips.length})`}
      {/if}
    </span>
  </h2>
  <div class="flex flex-wrap items-center gap-2">
    <button
      type="button"
      class="btn btn-sm"
      aria-pressed={showSelected}
      onclick={() => (showSelected = !showSelected)}
    >
      {chosen.length} selected
    </button>
    <button
      type="button"
      class="btn btn-neutral btn-sm"
      disabled={chosen.length < 2}
      onclick={() => goto(resolve("/edit"))}
    >
      Open editor
    </button>
  </div>
</div>

{#if visibleClips?.length}
  <ClipGrid clips={visibleClips} {selected} {toggle} />
{:else if !loading}
  <p class="text-base-content/70 py-8 text-center text-sm">
    {#if showSelected}
      Select at least two clips to open the editor.
    {:else if visibleClips}
      No clips found. Try a different search or fewer filters.
    {:else}
      Search the library to find clips for your compilation.
    {/if}
  </p>
{/if}

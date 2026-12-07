<script lang="ts">
  import { onDestroy } from "svelte";
  import { goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { api } from "#lib/api.js";
  import ClipGrid from "#lib/components/ClipGrid.svelte";
  import FilterForm from "#lib/components/FilterForm.svelte";
  import type { ClipSearch } from "#lib/types.js";
  import { getProjectWorkflow, selectedClips } from "#lib/workflow.svelte.js";

  const project = getProjectWorkflow();
  const workflow = project.draft;

  const searchController = new AbortController();
  onDestroy(() => searchController.abort());

  let loading = $state(false);
  let error = $state<string | null>(null);
  let showSelected = $state(false);
  let selected = $derived(new Set(workflow.selected));
  let chosen = $derived(selectedClips(workflow));
  let visibleClips = $derived(showSelected ? chosen : workflow.clips);
  let pagination = $derived(workflow.clipPagination);

  async function search(filters: ClipSearch, page = 0) {
    if (loading) return;
    loading = true;
    error = null;
    showSelected = false;
    try {
      const { content: clips, ...pagination } = await api.clips(
        filters,
        page,
        searchController.signal,
      );
      if (searchController.signal.aborted) return;
      const results = new Set(clips.map((clip) => clip.id));
      workflow.retainedClips = selectedClips(workflow).filter((clip) => !results.has(clip.id));
      workflow.clips = clips;
      workflow.search = filters;
      workflow.clipPagination = pagination;
      project.changed();
      return true;
    } catch (e) {
      if (searchController.signal.aborted) return;
      error = e instanceof Error ? e.message : String(e);
    } finally {
      loading = false;
    }
  }

  async function changePage(page: number) {
    if (workflow.search && (await search(workflow.search, page))) {
      window.scrollTo({ top: 0, behavior: "instant" });
    }
  }

  function toggle(id: string) {
    if (selected.has(id)) {
      workflow.selected = workflow.selected.filter((item) => item !== id);
      workflow.retainedClips = workflow.retainedClips.filter((clip) => clip.id !== id);
    } else {
      workflow.selected = [...workflow.selected, id];
    }
    project.changed();
  }

  function onResetSelected() {
    workflow.selected = [];
    workflow.retainedClips = [];
    project.changed();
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
  {#if !showSelected && pagination && (!pagination.first || !pagination.last)}
    <nav class="join" aria-label="Clip result pages">
      <button
        type="button"
        class="btn join-item btn-sm"
        disabled={loading || pagination.first}
        onclick={() => changePage(pagination.page - 1)}
      >
        Previous
      </button>
      <span
        class="join-item border-base-300 flex items-center border-y px-3 text-sm tabular-nums"
        aria-live="polite"
      >
        {pagination.page < pagination.totalPages
          ? `Page ${pagination.page + 1} of ${pagination.totalPages}`
          : `Page ${pagination.page + 1}`}
      </span>
      <button
        type="button"
        class="btn join-item btn-sm"
        disabled={loading || pagination.last}
        onclick={() => changePage(pagination.page + 1)}
      >
        Next
      </button>
    </nav>
  {/if}
  <div class="flex flex-wrap items-center gap-2">
    {#if chosen.length > 0}
      <button type="button" class="btn btn-sm" onclick={onResetSelected}>Reset selection</button>
    {/if}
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
      onclick={() => goto(resolve("/projects/[id]/edit", { id: project.project.id }))}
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

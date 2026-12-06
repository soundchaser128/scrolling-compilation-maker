<script lang="ts">
  import { goto } from '$app/navigation';
  import { resolve } from '$app/paths';
  import { onMount } from 'svelte';
  import { api } from '#lib/api.js';
  import type { RenderRequest } from '#lib/types.js';
  import RenderForm from '#lib/components/RenderForm.svelte';
  import RenderProgress from '#lib/components/RenderProgress.svelte';
  import { workflow, saveWorkflow, selectedClips } from '#lib/workflow.svelte.js';

  let chosen = $derived(selectedClips());
  let loading = $state(false);
  let error = $state<string | null>(null);
  onMount(() => {
    if (workflow.clips === null) void goto(resolve('/'), { replaceState: true });
    else if (chosen.length < 2) void goto(resolve('/clips'), { replaceState: true });
  });

  async function onRender(body: RenderRequest) {
    if (loading) return;
    loading = true;
    error = null;
    try {
      const { id } = await api.render(body);
      workflow.jobId = id;
      saveWorkflow();
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }
</script>

{#if workflow.clips !== null && chosen.length >= 2}
  {#if error}<div class="mb-6 alert alert-error" role="alert">{error}</div>{/if}
  {#if loading}<div class="mb-6 flex items-center gap-3 text-sm">
      <span class="loading loading-sm loading-spinner"></span> Working on it…
    </div>{/if}
  <a class="btn mb-5 -ml-3 btn-ghost btn-sm" href={resolve('/edit')}>← Back to editor</a>
  <RenderForm {onRender} {loading} />
  {#if workflow.jobId}
    {#key workflow.jobId}<RenderProgress id={workflow.jobId} />{/key}
  {/if}
{/if}

<script lang="ts">
  import { goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { onMount } from "svelte";
  import RenderForm from "#lib/components/RenderForm.svelte";
  import RenderProgress from "#lib/components/RenderProgress.svelte";
  import { getProjectWorkflow, selectedClips } from "#lib/workflow.svelte.js";

  const project = getProjectWorkflow();
  let chosen = $derived(selectedClips(project.draft));
  let error = $state<string | null>(null);

  onMount(() => {
    if (chosen.length < 2 && !project.renderId) {
      void goto(resolve("/projects/[id]", { id: project.project.id }), { replaceState: true });
    }
  });

  async function onRender() {
    error = null;
    try {
      await project.startRender();
    } catch (reason) {
      error = String(reason);
    }
  }
</script>

{#if error}<div class="alert alert-error mb-6" role="alert">{error}</div>{/if}
<a
  class="btn btn-ghost btn-sm mb-5 -ml-3"
  href={resolve("/projects/[id]/edit", { id: project.project.id })}
>
  ← Back to editor
</a>
{#if chosen.length >= 2}<RenderForm {onRender} />{/if}
{#if project.renderId}
  {#key project.renderId}<RenderProgress id={project.renderId} />{/key}
{/if}

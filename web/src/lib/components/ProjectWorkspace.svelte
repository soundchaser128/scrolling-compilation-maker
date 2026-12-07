<script lang="ts">
  import { beforeNavigate, goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { page } from "$app/state";
  import { untrack, type Snippet } from "svelte";
  import type { ProjectDetails } from "#lib/types.js";
  import { ProjectWorkflow, selectedClips, setProjectWorkflow } from "#lib/workflow.svelte.js";

  let { project, children }: { project: ProjectDetails; children: Snippet } = $props();
  const workflow = setProjectWorkflow(new ProjectWorkflow(untrack(() => project)));
  const stages = [
    { label: "Pick clips", route: "/projects/[id]" },
    { label: "Edit", route: "/projects/[id]/edit" },
    { label: "Render", route: "/projects/[id]/render" },
  ] as const;
  let step = $derived(stages.findIndex(({ route }) => route === page.route.id));
  let canEdit = $derived(selectedClips(workflow.draft).length >= 2);
  let discarding = false;
  let leaving = false;

  beforeNavigate(({ to, willUnload, cancel }) => {
    if (discarding) return;
    if (workflow.rendering) {
      cancel();
      return;
    }
    if (!workflow.dirty && !workflow.saving) return;
    if (willUnload) {
      cancel();
    } else if (to && to.params?.id !== project.id) {
      cancel();
      if (leaving || workflow.saveError) return;
      leaving = true;
      void workflow
        .flush()
        .then(async (saved) => {
          // The navigation target is already an app URL, including its base path.
          // eslint-disable-next-line svelte/no-navigation-without-resolve
          if (saved) await goto(to.url);
        })
        .finally(() => {
          leaving = false;
        });
    }
  });

  function discard() {
    if (!window.confirm("Discard your unsaved edits and reload this project?")) return;
    discarding = true;
    window.location.reload();
  }
</script>

<svelte:head><title>{project.name} — Scrolling Compilation Maker</title></svelte:head>

<div class="mb-5 flex flex-wrap items-start justify-between gap-4">
  <div class="min-w-0">
    <a class="text-sm underline-offset-4 hover:underline" href={resolve("/")}>← Projects</a>
    <h1 class="mt-1 text-3xl font-extrabold break-words">{project.name}</h1>
    {#if project.description}<p class="text-base-content/75 mt-1 whitespace-pre-wrap">
        {project.description}
      </p>{/if}
  </div>
  <div class="w-full sm:w-auto">
    <nav aria-label="Project workflow">
      <ol class="steps w-full text-sm font-semibold sm:w-80">
        {#each stages as stage, index (stage.route)}
          <li
            class={["step", { "step-neutral": index <= step }]}
            aria-current={index === step ? "step" : undefined}
          >
            {#if index !== step && (index === 0 || canEdit || (index === 2 && workflow.renderId))}
              <a
                class="underline-offset-4 hover:underline"
                href={resolve(stage.route, { id: project.id })}
              >
                {stage.label}
              </a>
            {:else}
              {stage.label}
            {/if}
          </li>
        {/each}
      </ol>
    </nav>
    <p class="text-base-content/70 mt-1 text-right text-xs" role="status">
      {workflow.rendering
        ? "Starting export…"
        : workflow.saving
          ? "Saving…"
          : workflow.saveError
            ? "Save paused"
            : workflow.dirty
              ? "Unsaved changes"
              : "Saved"}
    </p>
  </div>
</div>

{#if workflow.saveError}
  <div class="alert alert-error mb-4" role="alert">
    <span>{workflow.saveError}</span>
    {#if workflow.conflict}
      <button class="btn btn-sm" onclick={discard}>Reload project</button>
    {:else}
      <button class="btn btn-sm" onclick={() => workflow.flush()}>Retry save</button>
    {/if}
  </div>
{/if}

{@render children()}

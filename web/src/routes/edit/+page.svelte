<script lang="ts">
  import { goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { onMount } from "svelte";
  import ClipInspector from "#lib/components/ClipInspector.svelte";
  import CompilationOptions from "#lib/components/CompilationOptions.svelte";
  import CompilationPreview from "#lib/components/CompilationPreview.svelte";
  import TimingSettings from "#lib/components/TimingSettings.svelte";
  import { estimateVisibility, excerptRange } from "#lib/timing.js";
  import {
    compilationIssue,
    compilationRequest,
    saveWorkflow,
    selectedClips,
    workflow,
  } from "#lib/workflow.svelte.js";

  let chosen = $derived(selectedClips());
  let visibility = $derived(estimateVisibility(chosen, workflow.timing));
  let issue = $derived(compilationIssue(chosen, workflow.timing));
  let request = $derived(compilationRequest());
  let activeId = $state<string>();
  let activeIndex = $derived(
    Math.max(
      0,
      chosen.findIndex((clip) => clip.id === activeId),
    ),
  );
  let active = $derived(chosen[activeIndex]);
  let draggedId = $state<string>();
  let dropId = $state<string>();
  let settings: HTMLDialogElement;

  function registerSettings(dialog: HTMLDialogElement) {
    settings = dialog;
  }

  onMount(() => {
    if (workflow.clips === null) void goto(resolve("/"), { replaceState: true });
    else if (chosen.length < 2) void goto(resolve("/clips"), { replaceState: true });
  });

  function moveClip(id: string, to: number) {
    const order = chosen.map((clip) => clip.id);
    const from = order.indexOf(id);
    if (from < 0 || to < 0 || to >= order.length || from === to) return;

    order.splice(from, 1);
    order.splice(to, 0, id);
    activeId = id;
    workflow.selected = order;
    workflow.jobId = null;
    saveWorkflow();
  }

  function setStart(id: string, start: number) {
    const clip = chosen.find((item) => item.id === id);
    if (!clip || start === (workflow.ranges[id]?.[0] ?? 0)) return;
    workflow.ranges[id] = excerptRange(clip, start, visibility[id]);
    workflow.jobId = null;
    saveWorkflow();
  }

  function beginDrag(event: DragEvent, id: string) {
    if (!event.dataTransfer) return;
    draggedId = id;
    event.dataTransfer.effectAllowed = "move";
    event.dataTransfer.setData("text/plain", id);
  }

  function allowDrop(event: DragEvent, id: string) {
    if (!draggedId || !event.dataTransfer) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = "move";
    dropId = id;
  }

  function endDrag() {
    draggedId = undefined;
    dropId = undefined;
  }

  function dropClip(event: DragEvent, index: number) {
    if (!draggedId) return;
    event.preventDefault();
    moveClip(draggedId, index);
    endDrag();
  }
</script>

{#if active && chosen.length >= 2}
  <div class="mb-4 flex flex-wrap items-center justify-between gap-3">
    <a class="btn btn-ghost btn-sm -ml-3" href={resolve("/clips")}>← Pick clips</a>
    <div class="flex flex-wrap gap-2">
      <button class="btn btn-sm" onclick={() => settings.showModal()}>Output settings</button>
      <button
        class="btn btn-neutral btn-sm"
        disabled={issue !== null}
        onclick={() => goto(resolve("/render"))}>Continue to render</button
      >
    </div>
  </div>
  <div class="grid min-w-0 gap-4 lg:grid-cols-[minmax(0,1fr)_19rem]">
    <div class="rounded-box border-base-300 bg-base-100 min-w-0 overflow-hidden border">
      {#key JSON.stringify(request)}
        <CompilationPreview {request} {issue} />
      {/key}
    </div>
    <section
      class="rounded-box border-base-300 bg-base-100 min-w-0 border lg:col-span-2 lg:row-start-2"
      aria-labelledby="clip-order-title"
    >
      <div
        class="border-base-300 flex flex-wrap items-center justify-between gap-3 border-b px-4 py-3"
      >
        <div>
          <h2 class="text-sm font-bold" id="clip-order-title">Clip order</h2>
          <p class="text-base-content/70 text-xs tabular-nums" role="status">
            Clip {activeIndex + 1} of {chosen.length} selected
          </p>
        </div>
        <div class="flex flex-wrap gap-2">
          <button
            class="btn btn-sm"
            disabled={activeIndex === 0}
            onclick={() => moveClip(active.id, activeIndex - 1)}>← Move earlier</button
          >
          <button
            class="btn btn-sm"
            disabled={activeIndex === chosen.length - 1}
            onclick={() => moveClip(active.id, activeIndex + 1)}>Move later →</button
          >
        </div>
      </div>
      <ol class="flex gap-2 overflow-x-auto p-4" aria-label="Clips in playback order">
        {#each chosen as clip, index (clip.id)}
          {@const time = visibility[clip.id]}
          <li
            class={[
              "rounded-field w-44 shrink-0",
              dropId === clip.id &&
                draggedId !== clip.id &&
                "outline-neutral outline-2 outline-offset-2",
            ]}
            draggable="true"
            ondragstart={(event) => beginDrag(event, clip.id)}
            ondragover={(event) => allowDrop(event, clip.id)}
            ondrop={(event) => dropClip(event, index)}
            ondragend={endDrag}
          >
            <button
              class={[
                "btn h-auto min-h-20 w-full flex-col items-start gap-1 px-3 py-2 text-left",
                active.id === clip.id && "btn-neutral",
              ]}
              aria-pressed={active.id === clip.id}
              onclick={() => (activeId = clip.id)}
            >
              <span class="text-xs font-medium"
                >{index + 1} · {clip.file_type === "video" ? "Video" : "Image"}</span
              >
              <span class="w-full truncate" title={clip.title || undefined}
                >{clip.title || "Untitled clip"}</span
              >
              {#if time}
                <span class="text-xs font-normal tabular-nums"
                  >{time.enter.toFixed(1)}–{time.exit.toFixed(1)}s on screen</span
                >
              {/if}
            </button>
          </li>
        {/each}
      </ol>
    </section>
    <aside
      class="rounded-box border-base-300 bg-base-100 min-w-0 border p-4 lg:col-start-2 lg:row-start-1"
      aria-label="Clip inspector"
    >
      {#key active.id}
        <ClipInspector
          clip={active}
          start={workflow.ranges[active.id]?.[0] ?? 0}
          visibility={visibility[active.id]}
          onStart={(start) => setStart(active.id, start)}
        />
      {/key}
    </aside>
  </div>

  <dialog class="modal" {@attach registerSettings} aria-labelledby="settings-title">
    <div class="modal-box">
      <h2 id="settings-title" class="mb-4 text-lg font-bold">Output settings</h2>
      <TimingSettings />
      <div class="mt-4 grid gap-4 sm:grid-cols-2"><CompilationOptions /></div>
      <form method="dialog" class="modal-action">
        <button class="btn btn-neutral">Done</button>
      </form>
    </div>
    <form method="dialog" class="modal-backdrop">
      <button aria-label="Close output settings">Close</button>
    </form>
  </dialog>
{/if}

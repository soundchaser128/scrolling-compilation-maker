<script lang="ts">
  import { compilationIssue, getProjectWorkflow, selectedClips } from "#lib/workflow.svelte.js";

  const project = getProjectWorkflow();
  const workflow = project.draft;
  let { onRender }: { onRender: () => void } = $props();
  let chosen = $derived(selectedClips(workflow));
  let issue = $derived(compilationIssue(chosen, workflow.timing));
  let {
    viewportWidth: width,
    viewportHeight: height,
    durationSecs: duration,
  } = $derived(workflow.timing);

  function changed() {
    project.changed();
  }
</script>

<section class="card bg-base-100 card-border shadow-sm">
  <div class="card-body p-6 sm:p-8">
    <h2 class="text-xl font-bold">Encoding settings</h2>
    <p class="text-base-content/75 mb-4 text-sm tabular-nums">
      {chosen.length} clips · {width} × {height} · {duration ?? "–"}s
    </p>
    <div class="grid gap-5 sm:grid-cols-2 lg:grid-cols-3">
      <label class="field">
        <span>Codec</span><select
          class="select w-full"
          bind:value={workflow.encoding.codec}
          onchange={changed}
          disabled={project.rendering}
        >
          <option value="x264">H.264</option><option value="hevc">HEVC</option><option value="av1">
            AV1
          </option>
        </select>
      </label>
      <label class="field">
        <span>Quality</span><select
          class="select w-full"
          bind:value={workflow.encoding.quality}
          onchange={changed}
          disabled={project.rendering}
        >
          <option value="low">Low</option><option value="medium">Medium</option><option
            value="high"
          >
            High
          </option><option value="veryhigh">Very High</option>
        </select>
      </label>
      <label class="field">
        <span>Encoding effort</span><select
          class="select w-full"
          bind:value={workflow.encoding.effort}
          onchange={changed}
          disabled={project.rendering}
        >
          <option value="low">Low</option><option value="medium">Medium</option><option
            value="high"
          >
            High
          </option>
        </select>
      </label>
      <label class="rounded-box border-base-300 flex items-center gap-3 self-end border p-3">
        <input
          class="checkbox"
          type="checkbox"
          bind:checked={workflow.encoding.gpu}
          onchange={changed}
          disabled={project.rendering}
        /><span class="text-sm font-bold">GPU encoding</span>
      </label>
    </div>
    <div class="border-base-300 mt-6 border-t pt-6">
      {#if issue}<p class="text-base-content/75 mb-3 text-sm">{issue}</p>{/if}
      <button
        class="btn btn-neutral"
        onclick={onRender}
        disabled={issue !== null || project.rendering || project.conflict}
      >
        Render compilation
      </button>
    </div>
  </div>
</section>

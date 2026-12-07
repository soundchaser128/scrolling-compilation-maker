<script lang="ts">
  import { getProjectWorkflow } from "#lib/workflow.svelte.js";

  const project = getProjectWorkflow();
  const workflow = project.draft;

  function changed() {
    project.changed();
  }
</script>

<label class="field">
  <span>Overlay text</span>
  <select class="select w-full" bind:value={workflow.overlay} onchange={changed}>
    <option value="none">None</option>
    <option value="performers">Performers</option>
    <option value="tags">Tags</option>
  </select>
</label>
<label class="field">
  <span>Song URL</span>
  <input
    class="input w-full"
    type="url"
    bind:value={workflow.song}
    oninput={changed}
    placeholder="Optional"
  />
</label>

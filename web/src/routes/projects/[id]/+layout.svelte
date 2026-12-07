<script lang="ts">
  import ProjectWorkspace from "#lib/components/ProjectWorkspace.svelte";
  import type { LayoutProps } from "./$types";

  let { data, children }: LayoutProps = $props();
</script>

{#key data.project.id}
  <ProjectWorkspace project={data.project}>{@render children()}</ProjectWorkspace>
{/key}

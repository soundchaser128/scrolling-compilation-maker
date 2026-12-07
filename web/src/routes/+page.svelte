<script lang="ts">
  import { goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { onMount } from "svelte";
  import { api, ApiError } from "#lib/api.js";
  import type { ProjectSummary } from "#lib/types.js";

  let projects = $state<ProjectSummary[] | null>(null);
  let name = $state("");
  let description = $state("");
  let loading = $state(true);
  let creating = $state(false);
  let deleting = $state<string | null>(null);
  let listError = $state<string | null>(null);
  let createError = $state<string | null>(null);
  const date = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });

  async function load() {
    loading = true;
    listError = null;
    try {
      projects = await api.projects();
    } catch (reason) {
      listError = String(reason);
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void load();
  });

  async function create(event: SubmitEvent) {
    event.preventDefault();
    if (creating || !name.trim()) return;
    creating = true;
    createError = null;
    try {
      const { id } = await api.createProject(name.trim(), description.trim() || null);
      await goto(resolve("/projects/[id]", { id }));
    } catch (reason) {
      createError = String(reason);
    } finally {
      creating = false;
    }
  }

  async function remove(project: ProjectSummary) {
    if (deleting || !window.confirm(`Permanently delete “${project.name}”?`)) return;
    deleting = project.id;
    listError = null;
    try {
      await api.deleteProject(project.id, project.revision);
      projects = projects?.filter(({ id }) => id !== project.id) ?? [];
    } catch (reason) {
      if (reason instanceof ApiError && [404, 409].includes(reason.status)) {
        await load();
        listError ??= "The project changed. Review the refreshed list and try again.";
      } else {
        listError = String(reason);
      }
    } finally {
      deleting = null;
    }
  }
</script>

<svelte:head><title>Projects — Scrolling Compilation Maker</title></svelte:head>

<h1 class="mb-6 text-3xl font-extrabold">Projects</h1>
<div class="grid items-start gap-6 lg:grid-cols-[minmax(0,1fr)_22rem]">
  <section aria-label="Saved projects">
    {#if listError}
      <div class="alert alert-error mb-4" role="alert">
        <span>{listError}</span>
        <button class="btn btn-sm" onclick={load} disabled={loading}>Refresh list</button>
      </div>
    {/if}
    {#if loading}
      <p role="status">Loading projects…</p>
    {:else if projects?.length === 0}
      <p class="rounded-box border-base-300 bg-base-100 border px-5 py-8">
        Create a project to start a compilation.
      </p>
    {:else if projects}
      <ul class="grid gap-3">
        {#each projects as project (project.id)}
          <li
            class="rounded-box border-base-300 bg-base-100 flex flex-wrap items-center justify-between gap-3 border p-4"
          >
            <div class="min-w-0">
              <a
                class="font-bold break-words hover:underline"
                href={resolve("/projects/[id]", { id: project.id })}
              >
                {project.name}
              </a>
              <p class="text-base-content/70 text-sm">
                Updated {date.format(new Date(project.updated_at))}
              </p>
            </div>
            <button
              type="button"
              class="btn btn-ghost btn-sm text-error"
              onclick={() => remove(project)}
              disabled={deleting !== null}
              aria-label={`Delete ${project.name}`}
            >
              Delete
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </section>

  <form class="card card-border bg-base-100" onsubmit={create}>
    <div class="card-body">
      <h2 class="card-title">New project</h2>
      <label class="field">
        <span>Name</span><input class="input w-full" bind:value={name} required />
      </label>
      <label class="field">
        <span>Description (optional)</span><textarea
          class="textarea w-full"
          bind:value={description}></textarea>
      </label>
      {#if createError}<p class="text-error text-sm" role="alert">{createError}</p>{/if}
      <button class="btn btn-neutral mt-2" disabled={!name.trim() || creating}>
        {creating ? "Creating…" : "Create project"}
      </button>
    </div>
  </form>
</div>

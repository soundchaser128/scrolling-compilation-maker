import { error } from "@sveltejs/kit";
import { api, ApiError } from "#lib/api.js";
import type { LayoutLoad } from "./$types";

export const load: LayoutLoad = async ({ params, fetch }) => {
  const project = await api.project(params.id, fetch).catch((reason: unknown) => {
    error(reason instanceof ApiError ? reason.status : 503, String(reason));
  });
  if (project.draft_version !== 1) error(409, "This project uses an unsupported draft version.");
  return { project };
};

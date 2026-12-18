# Repository Guidelines

## Project Structure

- `server/src/` contains the Rust 2024 Axum API, render jobs, and GStreamer pipeline. `server/src/source/alexandria.rs` connects to Alexandria.
- `server/src/api/project.rs` handles the project API, and `server/src/database.rs` handles SQLite persistence. The server applies migrations from `server/migrations/` on startup.
- `web/src/routes/` contains the SvelteKit workflow pages. `web/src/lib/` contains shared TypeScript code and Svelte components. `web/src/app.css` defines global styles.
- Project pages live under `web/src/routes/projects/[id]/`. `web/src/lib/workflow.svelte.ts` manages draft state and autosave, and `web/src/lib/api.ts` is the frontend API client.

## Build and Development

Install Rust, Node.js, npm, `pkg-config`, and the GStreamer development libraries and plugins listed in `README.md`. Keep the `clip-streamer` checkout beside this repository for the shared `scrolling-media` crate.

Run the `just` recipes from the repository root. The server embeds `web/build/` in both debug and release builds. The root recipes that compile the server build the frontend first.

- Run `just install` to install frontend dependencies from the lockfile.
- Run `just run` to build and start the API and serve the embedded frontend.
- Run `just web::dev` in another terminal for live frontend development. Vite forwards `/api` to `127.0.0.1:3001`.
- Run `just build` to build the release binary.
- Run `just web::build` before compiling the server directly with Cargo if the frontend assets are missing or stale.

## Coding Style

Use four spaces and `snake_case` for Rust functions and modules. Use `just server::format` to format Rust with nightly rustfmt.

Use two spaces in frontend source and PascalCase for Svelte components, such as `ClipCard.svelte`. Use `just web::format` to apply Prettier formatting. Read `web/AGENTS.md` before editing the frontend.

## Testing

Run `just test` for the Rust suite. Place new tests in the relevant module’s `#[cfg(test)]` block. Name each test for its expected behavior. Render tests generate temporary media and require GStreamer plugins.

Run `just check` for Svelte and TypeScript diagnostics and `cargo check`. Run `just lint` for Prettier, ESLint, and Clippy. Use `just web::check` and `just web::lint` for frontend-only checks.

## Database

Use compile-time SQLx query macros such as `sqlx::query!()`, `sqlx::query_as!()`, and `sqlx::query_scalar!()`.

After changing SQL used by those macros or the schema they depend on, build the frontend assets and run `cargo sqlx prepare` from `server/` with `DATABASE_URL` pointing to a development SQLite database with the current migrations applied. Commit the updated query metadata in `server/.sqlx/` with the SQL changes.

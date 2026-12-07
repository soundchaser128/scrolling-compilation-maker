# Repository Guidelines

## Project Structure

- `server/src/` contains the Rust 2024 Axum API, render jobs, and GStreamer pipeline. `server/src/source/alexandria.rs` connects to Alexandria.
- `web/src/routes/` contains the SvelteKit workflow pages. `web/src/lib/` contains shared TypeScript code and Svelte components. `web/src/app.css` defines global styles.
- Rust tests live beside their implementation. The server embeds the generated frontend assets from `web/build/`.

## Build and Development

Install Rust, Node.js, npm, `pkg-config`, and the GStreamer development libraries and plugins listed in `README.md`. Keep the `clip-streamer` checkout beside this repository for the shared `scrolling-media` crate.

Run these commands from the repository root.

- Run `npm ci --prefix web` to install frontend dependencies from the lockfile.
- Run `npm run build --prefix web` to generate the frontend assets before a build that embeds them.
- Run `cargo run --manifest-path server/Cargo.toml` to start the API and serve the embedded frontend.
- Run `npm run dev --prefix web` in another terminal for live frontend development. Vite forwards `/api` to `127.0.0.1:3001`.
- Run `cargo build --release --manifest-path server/Cargo.toml` to build the release binary after the frontend build.

## Coding Style

Use four spaces and `snake_case` for Rust functions and modules. Run `cargo fmt --manifest-path server/Cargo.toml` before committing Rust changes.

Use two spaces in frontend source and PascalCase for Svelte components, such as `ClipCard.svelte`. Use `npm run format --prefix web` to apply Prettier formatting. Read `web/AGENTS.md` before editing the frontend.

## Testing

Run `cargo test --manifest-path server/Cargo.toml` for the Rust suite. Place new tests in the relevant module’s `#[cfg(test)]` block. Name each test for its expected behavior. Render tests generate temporary media and require GStreamer plugins.

Run `npm run check --prefix web` for Svelte and TypeScript diagnostics. Run `npm run lint --prefix web` for Prettier and ESLint checks.

## Database

Use `sqlx` query macros like `sqlx::query!()`, `sqlx::query_as!()` and `sqlx::query_scalar!()`, do not use the runtime query variants
like `sqlx::query()` and so on. Regenerate the sqlx query cache by running `cargo sqlx prepare`.
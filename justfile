mod web
mod server

[default]
default:
    @just --list --list-submodules

# Install frontend dependencies from the lockfile.
install: web::install

# Format Rust and frontend source.
format: server::format web::format

# Run Prettier, ESLint, and Clippy.
lint: web::lint web::build server::lint

# Run Svelte and TypeScript diagnostics, then check the Rust server.
check: web::check web::build server::check

# Run the Rust test suite with the built frontend assets.
test: web::build server::test

# Build the frontend and embed it in the release binary.
build: web::build server::build

# Build the frontend and run the server.
run: web::build server::run

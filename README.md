# Scrolling Compilation Maker

Make a vertical scrolling compilation from an Alexandria media pool. Select clips, choose a time range in each, and render a video to download. Each selected segment loops while the viewport scrolls across the strip. Video trims use stream copy, so the start and end can land on nearby keyframes.

## Requirements

Install Rust, Node.js and npm, and ffmpeg (including ffprobe). Install yt-dlp if you want to add a song from a URL. The configured Alexandria server and content storage must be reachable, including from the browser for video previews.

Keep the streamer checkout next to this repository in a directory named
`clip-streamer`. Cargo reads the shared `scrolling-media` crate from that checkout.
Both repositories need the changes that add the shared crate and the maker integration.

On Unix, install `pkg-config` and the GStreamer development libraries before
you build the server. Software H.264 exports also need the GStreamer runtime
plugins that provide `fdsrc`, `matroskademux`, `videocrop`, `videoconvert`,
`x264enc`, `h264parse`, and `mp4mux`. Exports with music also need
`audioconvert`, `avenc_aac`, and `aacparse`.

## Development

Build the frontend once before compiling the server, because the server embeds its assets:

```sh
cd web
npm ci
npm run build
cd ..
cargo run --manifest-path server/Cargo.toml
```

For frontend development, run `npm run dev` in `web` in another terminal and open the displayed Vite URL. Vite forwards `/api` requests to `127.0.0.1:3001`. The server listens on that address by default.

## Production

Build the frontend first, then the server:

```sh
npm ci --prefix web
npm run build --prefix web
cargo build --release --manifest-path server/Cargo.toml
./server/target/release/scm-server
```

The binary embeds the built frontend and serves the UI and API from one origin; no frontend files or Node runtime are needed at runtime. Open `http://127.0.0.1:3001`.

## Configuration

| Environment variable | Default | Purpose |
| --- | --- | --- |
| `ALEXANDRIA_API_URL` | `https://alexandria.soundchaser128.com` | Alexandria API base URL |
| `CONTENT_URL` | `https://content.r2.soundchaser128.com` | Media content base URL |
| `BIND_ADDR` | `127.0.0.1:3001` | HTTP listen address |
| `OUTPUT_DIR` | `./output` | Directory for rendered MP4 files |
| `GPU` | `false` | Set to `true` to use GPU encoding by default |

Choose filters and generate a pool, select at least two clips and adjust their ranges, then choose render settings and download the finished file. Jobs and selections are held in memory and are lost when the server or page is restarted.

## Render pipeline and live preview

FFmpeg composes the timeline, including clip order, trim ranges, looping, crop,
scroll easing, text, and music. On Unix, the maker pipes that timeline to
`scrolling-media` for software H.264 MP4 exports with even dimensions of at
least 16 pixels. Other export settings use the FFmpeg encoder and muxer.

The shared crate also supports HLS output. A browser preview can use the same
timeline with the HLS output in a separate preview job. Playback can start
after the job writes a complete segment. The preview job needs to stop and
remove its files when the preview expires or the settings change.

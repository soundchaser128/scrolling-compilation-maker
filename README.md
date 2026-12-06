# Scrolling Compilation Maker

Make a scrolling compilation from an Alexandria media pool. Select clips and set
their start times. Generate a preview on the clip selection page, or continue
to the render page to export an MP4.

## Requirements

Install Rust, Node.js, npm, and GStreamer with its development libraries.
Install `pkg-config` so Cargo can find GStreamer. Keep the streamer checkout
next to this repository in a directory named `clip-streamer`. Cargo reads the
shared `scrolling-media` crate from that checkout.

GStreamer needs plugins for HTTP sources, playback, and the codecs used by
your clips. Preview and H.264 export need `x264enc` and `h264parse`. Preview
needs `hlssink2`. Export needs `mp4mux`. Text overlays need `textoverlay`.
Music needs `avenc_aac`, `aacparse`, and `yt-dlp`. HEVC and AV1 exports need
`x265enc` and `svtav1enc`, respectively. GPU exports use VideoToolbox on macOS
or NVENC on other platforms. On macOS, AV1 uses the software encoder.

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

## Compilation preview

On the clip selection page, choose at least two clips and select **Generate
preview**. Playback becomes available after the first HLS segment. The preview
uses the current trim ranges, scroll settings, overlays, and music. Changes to
those settings clear the old preview. You can generate another one as needed.

Preview and export use the same timeline and GStreamer rendering code. Preview
uses H.264 and scales the longer edge to at most 720 pixels. Export uses the
chosen resolution, codec, and quality. Preview jobs expire after 15 minutes.

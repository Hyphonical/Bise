<p align="center">
  <img src="assets/header.svg" alt="Bise">
</p>

You point Bise at your photo library and describe what you're looking for. Bise
searches by meaning, not by filename or tags: every image becomes a vector, and
the closest matches to your words come back first.

Bise is local, offline semantic image search in pure Rust. Ask it for something
like *"a lighthouse at dusk"* and it finds the lighthouse for you.

[![crates.io](https://img.shields.io/crates/v/bise?style=flat-square)](https://crates.io/crates/bise)
[![license](https://img.shields.io/badge/license-AGPL--3.0-blue?style=flat-square)](LICENSE)

## <img src="assets/icons/features.svg" alt="" style="vertical-align: middle"> Features

- <img src="assets/icons/search.svg" alt="" width="18" style="vertical-align: middle"> **Semantic search** — search by text, by image ("find more like this"), or by both at once
- <img src="assets/icons/negative.svg" alt="" width="18" style="vertical-align: middle"> **Negative search** — tell Bise what to leave out with `--not`
- <img src="assets/icons/window.svg" alt="" width="18" style="vertical-align: middle"> **CLI + desktop + web** — use your terminal, the Tauri desktop window, or the browser UI; all three run from the same binary
- <img src="assets/icons/cluster.svg" alt="" width="18" style="vertical-align: middle"> **Clustering** — let Bise group your images for you, so you can browse instead of scrolling
- <img src="assets/icons/package.svg" alt="" width="18" style="vertical-align: middle"> **Single binary** — no Python environment, no container runtime, no cloud services to set up
- <img src="assets/icons/lock.svg" alt="" width="18" style="vertical-align: middle"> **Private by design** — your images never leave your machine; the web UI listens on localhost only

## <img src="assets/icons/quickstart.svg" alt="" style="vertical-align: middle"> Quickstart

Install Bise from [crates.io](https://crates.io/crates/bise):

```sh
cargo install bise
```

Then download the model (about 2.5 GB, required once) and index your photos:

```sh
bise download        # model weights, verified by checksum
bise index ~/photos  # embed every file and build your index
bise search "a lighthouse at dusk"
```

Index a folder and its subfolders separately if you like. When you search,
Bise finds all of them for you.

For the web UI, run:

```sh
bise serve --open
```

Running `bise` with no arguments opens the desktop window instead.

## <img src="assets/icons/commands.svg" alt="" style="vertical-align: middle"> Commands

| Command    | What it does                                                        |
|------------|---------------------------------------------------------------------|
| `bise`     | Open the desktop app                                                |
| `bise download`  | Download model weights (once)                                   |
| `bise index [path]`    | Index a folder (defaults to the current directory)        |
| `bise search [query]`  | Search by text, or by image with `--image`                  |
| `bise cluster [path]`  | Group indexed images into clusters                          |
| `bise serve`          | Start the local web UI (loopback only, port 8153 by default) |

Search options you can try:

```sh
# Combined text and image query
bise search "dog" --image ./photo.jpg --weight 0.3

# Exclude a description from the results
bise search "beach" --not "crowded"

# More results
bise search "birthday" --limit 25
```

`--weight` blends your text and image queries (0 = image only, 1 = text only).
`--no-color` turns off color output, for when you pipe the results elsewhere.

## <img src="assets/icons/how.svg" alt="" style="vertical-align: middle"> How it works

Under the hood, this is what Bise does with your files:

1. **Embed** — [Clipstral](https://huggingface.co/mistralai/Mistral-Multimodal-Embed-1B),
   Mistral's 1.24B-parameter dual encoder, runs natively on the
   [Burn](https://burn.dev) Flex backend (GPU via wgpu when available,
   CPU otherwise). Your text and your images land in the same 1024-dimensional
   space.
2. **Quantize** — each embedding is stored as a 512-byte code using a 4-bit
   TurboQuant-style codebook, so one million images fit in roughly half a gigabyte.
3. **Store** — quantized codes go into a per-folder `.bise/index.redb`
   ([redb](https://github.com/cberner/redb)), content-addressed by file hash,
   so identical images are embedded once regardless of how many copies or
   folders contain them.
4. **Search** — your query is embedded the same way, and Bise returns the
   nearest neighbors in quantized space. No server, no network, no telemetry.

Images are detected by their file headers (JPEG, PNG, GIF, TIFF, BMP, WebP).
A `.biseignore` file lets you keep certain folders out of your index.

## <img src="assets/icons/status.svg" alt="" style="vertical-align: middle"> Status

**Image search is complete. Video indexing is not yet implemented.**

The underlying model can embed video and the storage format already includes a
slot for timed video segments, but frame extraction and video indexing are not
implemented. If you index a video, Bise tells you video indexing is unavailable.

Your first index takes the longest, because it embeds every file once. After
that, only new and changed files are processed, and duplicate images never cost
you twice.

## <img src="assets/icons/build.svg" alt="" style="vertical-align: middle"> Building from source

Builds use the [`just`](https://just.systems) file. You'll need Rust,
[Bun](https://bun.sh), and `just`:

```sh
just build    # build the UI and the release binary
just run      # build and run
just check    # fmt + clippy + tests
```

The binary is written to `target/release/bise` (or `bise.exe` on Windows).

## <img src="assets/icons/license.svg" alt="" style="vertical-align: middle"> License

AGPL-3.0 — see [LICENSE](LICENSE). The Clipstral weights are Apache-2.0,
credited to Mistral AI.

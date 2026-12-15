<p align="center">
<img src="assets/header-dark.svg#gh-dark-mode-only" alt="Bise">
<img src="assets/header-light.svg#gh-light-mode-only" alt="Bise">
</p>

Point Bise at a folder of photos and videos and describe what you're looking
for. Ask for *"a lighthouse at dusk"* and Bise finds images and clips that show
it, even if the files have no useful names or tags.

Indexing and search run on your machine, offline after the model download.

<p align="center">
<a href="https://crates.io/crates/bise"><img src="assets/shields/version.svg" alt="version 0.5.0"></a>
<a href="LICENSE"><img src="assets/shields/license.svg" alt="license AGPL-3.0-only"></a>
<img src="assets/shields/language.svg" alt="language Rust 2024">
<img src="assets/shields/platform.svg" alt="platform Windows, macOS, Linux">
</p>

<p align="center">
<strong>Contents</strong><br>
01 <a href="#features">Features</a> · 02 <a href="#demo">Demo</a> · 03 <a href="#status">Status</a> · 04 <a href="#quickstart">Quickstart</a> · 05 <a href="#commands">Commands</a> · 06 <a href="#how-it-works">How it works</a> · 07 <a href="#video-indexing">Video indexing</a> · 08 <a href="#updating-an-index">Updating an index</a> · 09 <a href="#clustering">Clustering</a> · 10 <a href="#building-from-source">Building from source</a> · 11 <a href="#license">License</a>
</p>

<a name="features"></a>

<img src="assets/chapters/01-features-dark.svg#gh-dark-mode-only" alt="Features">
<img src="assets/chapters/01-features-light.svg#gh-light-mode-only" alt="Features">

- <img src="assets/icons/search.svg" alt="" width="18" style="vertical-align: middle"> **Semantic search** — search by text, by image ("find more like this"), or by both at once
- <img src="assets/icons/negative.svg" alt="" width="18" style="vertical-align: middle"> **Negative search** — tell Bise what to leave out with `--not`
- <img src="assets/icons/window.svg" alt="" width="18" style="vertical-align: middle"> **CLI + desktop + web** — use your terminal, the Tauri desktop window, or the browser UI; all three run from the same binary
- <img src="assets/icons/cluster.svg" alt="" width="18" style="vertical-align: middle"> **Clustering** — let Bise group your images for you, so you can browse instead of scrolling
- <img src="assets/icons/package.svg" alt="" width="18" style="vertical-align: middle"> **Single binary** — no Python environment, no container runtime, no cloud services to set up
- <img src="assets/icons/lock.svg" alt="" width="18" style="vertical-align: middle"> **Private by design** — your photos and videos stay on your machine; the web UI listens on localhost only
<a name="demo"></a>

<img src="assets/chapters/02-demo-dark.svg#gh-dark-mode-only" alt="Demo">
<img src="assets/chapters/02-demo-light.svg#gh-light-mode-only" alt="Demo">

<p align="center">
<img src="assets/demo.gif" alt="Bise demo" width="720">
</p>

<a name="status"></a>

<img src="assets/chapters/03-status-dark.svg#gh-dark-mode-only" alt="Status">
<img src="assets/chapters/03-status-light.svg#gh-light-mode-only" alt="Status">

The web UI (`bise serve`) is under development. It may load, but screens,
search, and indexing are incomplete and likely broken in places — if
something does not work there, that is expected, not a problem with
your setup.

For now, use the CLI or the desktop app. `bise search` and `bise index`
are the supported paths, and everything in this README applies to them.

<a name="quickstart"></a>

<img src="assets/chapters/04-quickstart-dark.svg#gh-dark-mode-only" alt="Quickstart">
<img src="assets/chapters/04-quickstart-light.svg#gh-light-mode-only" alt="Quickstart">

Install Bise from [crates.io](https://crates.io/crates/bise):

```sh
cargo install bise
```

Download the model once (about 2.5 GB), then index and search a folder.
Replace `./library` with your own folder:

```sh
bise download
bise index ./library
bise search "a lighthouse at dusk" --path ./library
```

Indexing scans subfolders too. If you index a subfolder separately, a search
from its parent can still find results from that index.

For the web UI, run:

```sh
bise serve ./library --open
```

Running `bise` with no arguments opens the desktop window instead.

<a name="commands"></a>

<img src="assets/chapters/05-commands-dark.svg#gh-dark-mode-only" alt="Commands">
<img src="assets/chapters/05-commands-light.svg#gh-light-mode-only" alt="Commands">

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

# Steer results away from crowded beaches
bise search "beach" --not "crowded"

# More results
bise search "birthday" --limit 25
```

`--weight` blends your text and image queries (0 = image only, 1 = text only).
`--no-color` turns off color output, for when you pipe the results elsewhere.

<a name="how-it-works"></a>

<img src="assets/chapters/06-how-it-works-dark.svg#gh-dark-mode-only" alt="How it works">
<img src="assets/chapters/06-how-it-works-light.svg#gh-light-mode-only" alt="How it works">

Under the hood, this is what Bise does with your files:
  
1. **Embed** — [Clipstral](https://huggingface.co/mistralai/Mistral-Multimodal-Embed-1B),
   Mistral's 1.24B-parameter dual encoder, runs natively on the
   [Burn](https://burn.dev) Flex backend (GPU via wgpu when available,
   CPU otherwise). Text, images, and videos land in the same 1024-dimensional
   space.
2. **Quantize** — each embedding is stored as a 512-byte code using a 4-bit
   TurboQuant-style codebook. A million embeddings take about 512 MB before database overhead.
3. **Store** — quantized codes go into a per-folder `.bise/index.redb`
   ([redb](https://github.com/cberner/redb)), content-addressed by file hash,
   so identical files share an embedding within the same index.
4. **Search** — your query is embedded the same way, and Bise returns the
   closest matches first. Search works offline.

Bise detects media by file headers, not extensions. It supports JPEG, PNG,
GIF, TIFF, BMP, and WebP images. Use `.biseignore` to skip files or folders.

<a name="video-indexing"></a>

<img src="assets/chapters/07-video-indexing-dark.svg#gh-dark-mode-only" alt="Video indexing">
<img src="assets/chapters/07-video-indexing-light.svg#gh-light-mode-only" alt="Video indexing">

Video indexing is optional. Put `ffmpeg` and `ffprobe` on `PATH` to index
MP4, MOV, Matroska, WebM, and AVI alongside images. If either tool is missing,
Bise warns once and keeps indexing images. Use `bise index --images` to skip
the tool check and scan only images.
Bise does not download either tool.

Bise samples up to 16 evenly spaced frames in memory. Each video gets one
search result for the whole clip, not a timestamp. Short events can fall
between frames. Bise doesn't index audio or write extracted frames to disk.
Video is supported as a result, not as a search input or for clustering.

<a name="updating-an-index"></a>

<img src="assets/chapters/08-updating-an-index-dark.svg#gh-dark-mode-only" alt="Updating an index">
<img src="assets/chapters/08-updating-an-index-light.svg#gh-light-mode-only" alt="Updating an index">

Run `bise index` again to pick up new and changed files. Use `--force` to
re-embed files or `--prune` to drop entries for files you've deleted.
Neither option deletes your media.

<a name="clustering"></a>

<img src="assets/chapters/09-clustering-dark.svg#gh-dark-mode-only" alt="Clustering">
<img src="assets/chapters/09-clustering-light.svg#gh-light-mode-only" alt="Clustering">

Let Bise group similar images so you can browse instead of scrolling:

```sh
bise cluster ./library
```

This needs an index first — run `bise index` if you haven't. It covers
images only, and it doesn't change your index or your files.

There is no number of clusters to choose. Bise finds stable groups on its
own and leaves everything else under Unassigned, instead of forcing it
into a group. Each cluster lists its cohesion — how similar its images
are to each other, shown as a percentage — and a representative image,
the one most like the rest of the group. Clusters are ordered by
cohesion, tightest first. Identical files count once toward a cluster's
size, but every copy is listed.

Two options tune the grouping (defaults shown):

```sh
bise cluster ./library --min-cluster-size 5 --min-samples 5
```

`--min-cluster-size` is the smallest group Bise will report, and
`--min-samples` controls how densely images must sit to count as a
group. With fewer than 5 unique images in the index, everything lands
in Unassigned. Clustering compares every pair of images, so it takes
longer as the index grows.

<a name="building-from-source"></a>

<img src="assets/chapters/10-building-from-source-dark.svg#gh-dark-mode-only" alt="Building from source">
<img src="assets/chapters/10-building-from-source-light.svg#gh-light-mode-only" alt="Building from source">

Builds use Rust, [`just`](https://just.systems), and [NSH 0.9.0](https://github.com/longbridge/nsh/releases/tag/v0.9.0).
Install the `wasm32-unknown-unknown` Rust target and put Clang on `PATH` for the
NSH web build.

```sh
just build     # build the UI and the release binary
just run       # build and run
just check     # fmt + clippy + tests
just run serve # serve the embedded NSH web UI and Bise API
```

The binary is written to `target/release/bise` (or `bise.exe` on Windows).

<a name="license"></a>

<img src="assets/chapters/11-license-dark.svg#gh-dark-mode-only" alt="License">
<img src="assets/chapters/11-license-light.svg#gh-light-mode-only" alt="License">

AGPL-3.0 — see [LICENSE](LICENSE). The Clipstral weights are Apache-2.0,
credited to Mistral AI.

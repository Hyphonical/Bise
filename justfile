set windows-shell := ["powershell.exe", "-NoLogo", "-Command"]

default: build

build: frontend
    cargo build --release

frontend:
    cd ui; bun install --frozen-lockfile; bun run build

dev:
    cd ui; bun run dev

backend:
    cargo run

[unix]
run *args: build
    ./target/release/bise {{args}}

[windows]
run *args: build
    .\target\release\bise.exe {{args}}

check:
    cargo fmt --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace --all-targets

[unix]
clean:
    cargo clean

[windows]
clean:
    cargo clean

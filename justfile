set windows-shell := ["powershell.exe", "-NoLogo", "-Command"]

default: build

build: nsh-web
    cargo build --locked --release

backend: nsh-web
    cargo run

nsh: run

[working-directory: 'nsh']
nsh-web:
    nsh package --target web --out .nsh/out/web

nsh-android: (nsh-package "android")

nsh-ios-simulator: (nsh-package "ios-simulator")

[working-directory: 'nsh']
nsh-ios identity profile:
    nsh package --target ios --sign "{{identity}}" --profile "{{profile}}"

[private]
[working-directory: 'nsh']
nsh-package target launch="":
    nsh package --target {{target}} {{launch}}

[unix]
run *args: build
    ./target/release/bise {{args}}

[windows]
run *args: build
    .\target\release\bise.exe {{args}}

[unix]
package *args: build
    mkdir -p dist
    cp target/release/bise dist/bise
    ./dist/bise {{args}}

[windows]
package *args: build
    New-Item -ItemType Directory -Force dist
    Copy-Item target/release/bise.exe dist/bise.exe -Force
    .\dist\bise.exe {{args}}

check: nsh-web
    cargo fmt --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace --all-targets

[unix]
clean:
    cargo clean

[windows]
clean:
    cargo clean

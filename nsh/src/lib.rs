mod advanced;
#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
mod desktop;
mod header;
mod idle;
mod palette;

use nsh_core::element::AssetFile;
use nsh_core::element::AssetKind;
use nsh_core::element::DECLARATIONS;
use nsh_core::element::desktop::window as app_window;
use nsh_core::prelude::*;
use nsh_core::shader::Shader;

use crate::palette::BACKGROUND;
use crate::palette::MONO;

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
pub use desktop::run_desktop;

// ── Constants ────────────────────────────────────────────────────────────────
const BACKDROP: &str = include_str!("backdrop.wgsl");
const ASSETS: &[AssetFile] = &[AssetFile {
    uri: MONO.uri,
    source: if cfg!(debug_assertions) || DECLARATIONS {
        Some(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/nsh/assets/JetBrainsMono.woff2"
        ))
    } else {
        None
    },
    kind: AssetKind::Font,
}];

// ── Functions ────────────────────────────────────────────────────────────────
#[native_module("bise/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>().assets(ASSETS);
}

#[component]
pub fn App() -> impl IntoElement {
    let program = match Shader::compile(BACKDROP) {
        Ok(program) => Some(program),
        Err(error) => {
            eprintln!("failed to compile backdrop shader: {error}");
            None
        }
    };

    app_window().id("main").title("Bise").content(move || {
        let query = signal(String::new());
        let advanced_open = signal(false);

        view()
            .flex_1()
            .bg(BACKGROUND)
            .child(program.clone().map(|program| {
                shader()
                    .source(program)
                    .absolute()
                    .inset_0()
                    .flex_1()
                    .uniform("background", || {
                        Hsla::from(if dark() { rgb(0x141414) } else { rgb(0xffffd4) })
                    })
                    .uniform("foreground", || {
                        Hsla::from(if dark() { rgb(0xffffd4) } else { rgb(0x141414) })
                    })
                    .paused(reduce_motion)
                    .accessibility_elements_hidden(true)
            }))
            .child(
                view()
                    .flex_1()
                    .px(px(20.0))
                    .pt(px(17.0))
                    .pb(px(20.0))
                    .child(header::header(query, advanced_open))
                    .child(view().pt(px(10.0)).pb(px(10.0)).child(idle::status_line()))
                    .child(idle::welcome()),
            )
            .child(when(advanced_open, move || {
                advanced::window(advanced_open, query.get_untracked())
            }))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backdrop_shader_compiles() {
        assert!(Shader::compile(BACKDROP).is_ok());
    }
}

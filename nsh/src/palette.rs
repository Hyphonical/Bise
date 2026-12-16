use nsh_core::element::FontAsset;
use nsh_core::prelude::*;

// ── Constants ────────────────────────────────────────────────────────────────
pub(crate) const MONO: FontAsset = FontAsset {
    uri: "asset:/@bise/JetBrainsMono.woff2",
    family: "JetBrains Mono",
};
pub(crate) const BACKGROUND: AdaptiveColor = AdaptiveColor::rgb(0xffffd4, 0x141414);
pub(crate) const FOREGROUND: AdaptiveColor = AdaptiveColor::rgb(0x141414, 0xffffd4);
pub(crate) const MUTED: AdaptiveColor = AdaptiveColor::rgb(0x687274, 0x778385);
pub(crate) const FRAME: AdaptiveColor = AdaptiveColor::rgb(0x8a989b, 0x44474a);
pub(crate) const CONTROL: AdaptiveColor = AdaptiveColor::rgb(0xffffff, 0x262626);

// SPDX-License-Identifier: AGPL-3.0-only
//! Terminal palette.

// ── Constants ────────────────────────────────────────────────────────────────
pub(crate) const FOREGROUND: Rgb = Rgb(0xFF, 0xFF, 0xD4);
pub(crate) const GREEN: Rgb = Rgb(0xAF, 0xB9, 0x7A);
pub(crate) const RED: Rgb = Rgb(0xC0, 0x6D, 0x44);
pub(crate) const YELLOW: Rgb = Rgb(0xE2, 0xC0, 0x69);
pub(crate) const BLUE: Rgb = Rgb(0x44, 0x47, 0x4A);
pub(crate) const CYAN: Rgb = Rgb(0x77, 0x83, 0x85);

// ── Types ────────────────────────────────────────────────────────────────────
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Rgb(pub(crate) u8, pub(crate) u8, pub(crate) u8);

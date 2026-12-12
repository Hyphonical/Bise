// SPDX-License-Identifier: AGPL-3.0-only
//! Loopback host validation.

pub(crate) fn check_host(host: &str) -> bool {
    host == "127.0.0.1" || host == "localhost"
}

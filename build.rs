// SPDX-License-Identifier: AGPL-3.0-only
//! Embeds the Windows application icon.

fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=nsh/.nsh/out/web");

    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/bise.rc");
        println!("cargo:rerun-if-changed=assets/bise.ico");
        embed_resource::compile("assets/bise.rc", embed_resource::NONE)
            .manifest_required()
            .map_err(std::io::Error::other)?;
    }

    Ok(())
}

// SPDX-License-Identifier: AGPL-3.0-only

use super::Tokenizer;

#[test]
#[ignore = "requires the local model tokenizer"]
fn text_tokens_include_start_and_end() -> anyhow::Result<()> {
    let tokenizer = Tokenizer::load(concat!(env!("CARGO_MANIFEST_DIR"), "/model/tokenizer.json"))?;
    let tokens = tokenizer.encode("a dog on a beach")?;
    assert_eq!(tokens.first(), Some(&1));
    assert_eq!(tokens.last(), Some(&2));
    Ok(())
}

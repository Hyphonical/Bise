// SPDX-License-Identifier: AGPL-3.0-only

use super::byte_range;

#[test]
fn resolves_single_byte_ranges() {
    let cases = [
        ("bytes=0-0", Some(0..1)),
        ("bytes=8-99", Some(8..10)),
        ("bytes=5-", Some(5..10)),
        ("bytes=-3", Some(7..10)),
        ("bytes=10-", None),
        ("bytes=0-1,4-5", None),
    ];
    for (request, expected) in cases {
        assert_eq!(byte_range(request, 10), expected, "{request}");
    }
}

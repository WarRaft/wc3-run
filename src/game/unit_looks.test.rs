use super::*;

#[test]
fn whats_kept_is_read_back() {
    let all = Look { revealed: 6, hidden: 1, undetected: 2, immune: true, ghost: true, aimed: Some(2), level: Some([None, Some(3)]), portrait: "a.mdx".into() };
    let looks = BTreeMap::from([((1, 2), all), ((3, 4), Look { level: Some([None; 2]), ..Look::default() }), ((5, 6), Look::default())]);
    let mut w = Vec::new();
    write(&looks, &mut w);
    assert_eq!(read(&mut saved::Reader(&w)).unwrap(), looks);
}

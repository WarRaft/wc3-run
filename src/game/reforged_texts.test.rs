use super::*;

#[test]
fn a_texts_marks_are_the_games_only() {
    let p = |t: &'static str| parts(t.as_bytes()).into_iter().map(|(m, p)| (m, std::str::from_utf8(p).unwrap())).collect::<Vec<_>>();
    assert_eq!(p("Heals <AHhb,DataA1>."), [(false, "Heals "), (true, "<AHhb,DataA1>"), (false, ".")]);
    assert_eq!(p("<Ainf,DataA1,%>% <a,b>"), [(true, "<Ainf,DataA1,%>"), (false, "% "), (true, "<a,b>")]);
    // Not whole, no mark, one in another, a third part unknown.
    for t in ["a < b", "<", "<AHhb", "<AHhb,", "<x>", "<,>", "<AHhb,DataA1,", "<a,b,c>", "<a,b,%,%>"] {
        assert_eq!(p(t), [(false, t)]);
    }
    assert_eq!(p("<<a,b>"), [(false, "<"), (true, "<a,b>")]);
    assert_eq!(p(""), []);
    let long = format!("<{},b>", "a".repeat(64));
    assert_eq!(parts(long.as_bytes()), [(false, long.as_bytes())]);
}

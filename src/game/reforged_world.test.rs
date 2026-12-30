use super::*;

fn folder(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("wc3-run-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn only_checkpoints_still_as_written_are_deleted() {
    let d = folder("checkpoints");
    let there = |n: &str| d.join(n).exists();
    std::fs::write(d.join("Players.w3z"), "a save of the player's").unwrap();
    for n in ["A.w3z", "B.w3z", "C.w3z"] {
        std::fs::write(d.join(n), n).unwrap();
        note(&d, n, 2);
    }
    assert!(!there("A.w3z") && there("B.w3z") && there("C.w3z"));
    // B saved over by something else: no longer a checkpoint.
    std::fs::write(d.join("B.w3z"), "another's").unwrap();
    for n in ["D.w3z", "E.w3z"] {
        std::fs::write(d.join(n), n).unwrap();
        note(&d, n, 2);
    }
    assert!(there("B.w3z") && !there("C.w3z") && there("D.w3z") && there("E.w3z") && there("Players.w3z"));
    // The same name again is the newest, one checkpoint.
    std::fs::write(d.join("D.w3z"), "D again").unwrap();
    note(&d, "D.w3z", 2);
    std::fs::write(d.join("F.w3z"), "F").unwrap();
    note(&d, "F.w3z", 2);
    assert!(there("D.w3z") && !there("E.w3z") && there("F.w3z"));
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn the_list_names_no_file_elsewhere() {
    assert!(Made::read("3 100 A save.w3z").is_some());
    for bad in ["3 100 ../A.w3z", "3 100 ..\\A.w3z", "3 100 C:A.w3z", "3 100 A.txt", "A.w3z", ""] {
        assert!(Made::read(bad).is_none(), "{bad}");
    }
}

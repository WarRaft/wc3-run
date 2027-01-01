use super::*;

#[test]
fn a_command_is_the_buttons() {
    let build = Command::Order { ability: 0x4148_6275, order: 0x6862_6172 };
    assert!(build.is(0x4148_6275, 0x6862_6172));
    assert!(!build.is(0x4148_6275, 0x6866_6F6F));
    assert!(!build.is(0x4171_7565, 0x6862_6172));
    // No ability: any's.
    assert!(Command::Order { ability: 0, order: 851972 }.is(0x416D_6F76, 851972));
}

#[test]
fn whats_registered_is_saved() {
    let all = vec![
        Registered { trigger: 0x10_0001, agent: (5, 6), command: Command::Order { ability: 0, order: 851972 }, its: 9 },
        Registered { trigger: 0x10_0002, agent: (7, 8), command: Command::Upgrade(0x5268_6D65), its: 10 },
    ];
    *REGISTERED.lock().unwrap() = all.clone();
    let mut w = Vec::new();
    save(&mut w);
    forget();
    load(&mut jass_vm::vm::saved::Reader(&w), true).unwrap();
    assert_eq!(*REGISTERED.lock().unwrap(), all);
    forget();
}

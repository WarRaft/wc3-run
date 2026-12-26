//! Which functions of a script only look: a filter or a condition such as
//! `return GetUnitTypeId(GetFilterUnit()) == 'hfoo'`. The game makes a
//! thread for each run of one (its 256 registers, its frames, its number),
//! five times what the function itself takes; one that only looks needs
//! none ([`super::game`]'s `on_evaluate`).
//!
//! It sets no global and no field, makes and lets go of no object, has no
//! loop and no recursion (so the game's limit of operations is never met),
//! and calls only its like and [`LOOKS`]. Then running it twice is as
//! running it once, too: a fault (a variable not set) is left to the game.

use jass_vm::vm::{Op, Program};
use std::collections::HashMap;

/// Natives that only read the game's state, and neither the thread running
/// (its machine's tables, 0x6F4C34D0 with 5) nor the trigger's (the stack at
/// `[0x6FAB65F4]+0xC`): looked for in all each of them calls. None with a
/// string (their numbers are a thread's to give).
const LOOKS: &[&str] = &[
    "GetFilterUnit", "GetFilterItem", "GetFilterDestructable", "GetFilterPlayer", "GetEnumUnit", "GetEnumPlayer",
    "GetTriggerUnit", "GetTriggerPlayer", "GetAttacker", "GetDyingUnit", "GetKillingUnit", "GetManipulatedItem",
    "GetSpellAbilityId", "GetSpellTargetUnit", "GetIssuedOrderId", "GetExpiredTimer",
    "GetUnitTypeId", "GetItemTypeId", "GetDestructableTypeId", "GetUnitRace", "GetOwningPlayer", "Player", "GetPlayerId",
    "IsUnitType", "IsUnitEnemy", "IsUnitAlly", "IsUnitOwnedByPlayer", "IsUnitInGroup", "IsUnitHidden", "IsUnitIllusion", "IsUnitPaused",
    "GetWidgetLife", "GetUnitState", "GetUnitAbilityLevel", "GetUnitX", "GetUnitY", "GetUnitUserData", "GetUnitCurrentOrder", "GetHeroLevel", "GetUnitLevel",
    "IsPlayerInForce", "GetPlayerController", "GetPlayerSlotState",
];

/// Whether function `f` only looks (`known`: those found so far).
pub fn only_looks(program: &Program, f: u32, known: &mut HashMap<u32, bool>) -> bool {
    if let Some(&k) = known.get(&f) {
        return k;
    }
    // Till it's found: a call of itself is a recursion.
    known.insert(f, false);
    let func = &program.functions[f as usize];
    let is = func.code.iter().enumerate().all(|(at, op)| match *op {
        Op::Int { .. } | Op::Real { .. } | Op::Bool { .. } | Op::Str { .. } | Op::Null { .. } | Op::Code { .. } | Op::Move { .. } => true,
        Op::Global { .. } | Op::GlobalArray { .. } | Op::LocalArray { .. } | Op::SetLocalArray { .. } => true,
        Op::Unary { .. } | Op::Binary { .. } | Op::Return | Op::ReturnValue { .. } => true,
        Op::Jump { to } | Op::JumpIf { to, .. } | Op::JumpIfNot { to, .. } => to as usize > at,
        Op::Call { f, .. } => only_looks(program, f, known),
        Op::Native { n, .. } => LOOKS.contains(&program.natives[n as usize].name.as_str()),
        _ => false,
    });
    known.insert(f, is);
    is
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_filter_that_only_looks_and_those_that_do_more() {
        let common = b"type handle extends handle\ntype unit extends handle\nnative GetFilterUnit takes nothing returns unit\nnative GetUnitTypeId takes unit u returns integer\nnative KillUnit takes unit u returns nothing\n";
        let common = String::from_utf8_lossy(common).replace("type handle extends handle\n", "");
        let script = "globals\ninteger want = 5\ninteger seen = 0\nendglobals\n\
            function Is takes unit u returns boolean\nif u == null then\nreturn false\nendif\nreturn GetUnitTypeId(u) == want\nendfunction\n\
            function Looks takes nothing returns boolean\nreturn Is(GetFilterUnit())\nendfunction\n\
            function Counts takes nothing returns boolean\nset seen = seen + 1\nreturn true\nendfunction\n\
            function Kills takes nothing returns boolean\ncall KillUnit(GetFilterUnit())\nreturn true\nendfunction\n\
            function Loops takes nothing returns boolean\nloop\nexitwhen want > 0\nendloop\nreturn true\nendfunction\n\
            function Calls takes nothing returns boolean\nreturn Counts()\nendfunction\n\
            function Itself takes nothing returns boolean\nif want > 0 then\nreturn true\nendif\nreturn Itself()\nendfunction\n\
            function main takes nothing returns nothing\nendfunction\nfunction config takes nothing returns nothing\nendfunction\n";
        let p = wc3_build::bytecode::strict(&[("common.j", common.as_bytes()), ("war3map.j", script.as_bytes())]).unwrap();
        let mut known = HashMap::new();
        let looks: Vec<&str> = ["Is", "Looks", "Counts", "Kills", "Loops", "Calls", "Itself"].into_iter().filter(|n| only_looks(&p, p.function(n).unwrap(), &mut known)).collect();
        assert_eq!(looks, ["Is", "Looks"]);
    }
}

use super::*;

fn chunk(tag: &[u8; 4], body: Vec<u8>) -> Vec<u8> {
    let mut b = tag.to_vec();
    b.extend((body.len() as u32).to_le_bytes());
    b.extend(body);
    b
}

fn words(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|w| w.to_le_bytes()).collect()
}

fn named_node(name: &str, n: u32) -> Vec<u8> {
    let mut b = words(&[96]);
    b.extend(name.as_bytes());
    b.resize(84, 0);
    b.extend(words(&[n, u32::MAX, 0]));
    b
}

fn texture(replaced: u32, path: &str) -> Vec<u8> {
    let mut b = words(&[replaced]);
    b.extend(path.as_bytes());
    b.resize(268, 0);
    b
}

#[test]
fn a_model_is_read() {
    let mut mdx = b"MDLX".to_vec();
    mdx.extend(chunk(b"VERS", words(&[800])));
    mdx.extend(chunk(b"TEXS", [texture(0, "Textures\\Footman.blp"), texture(1, "")].concat()));
    let layer = |t: u32| words(&[28, 0, 0, t, u32::MAX, 0, 0]);
    let material = |layers: &[u32]| {
        let mut b = words(&[20 + 28 * layers.len() as u32, 0, 0, u32::from_le_bytes(*b"LAYS"), layers.len() as u32]);
        layers.iter().for_each(|&t| b.extend(layer(t)));
        b
    };
    mdx.extend(chunk(b"MTLS", [material(&[0]), material(&[1, 0])].concat()));
    let mut stand = b"Stand - 2".to_vec();
    stand.resize(80, 0);
    stand.extend(words(&[0, 1000, 0, 0, 2.5f32.to_bits()]));
    stand.resize(132, 0);
    mdx.extend(chunk(b"SEQS", stand));
    let mut bone = named_node("Bone_Head", 1);
    bone.extend(words(&[0, 0]));
    mdx.extend(chunk(b"BONE", bone));
    mdx.extend(chunk(b"HELP", named_node("Root", 0)));
    let mut point = words(&[4 + 96 + 264]);
    point.extend(named_node("Hand Right Ref", 2));
    point.resize(4 + 96 + 260, 0);
    point.extend(words(&[5]));
    mdx.extend(chunk(b"ATCH", point));
    let mut event = named_node("SNDXABCD", 3);
    event.extend(words(&[u32::from_le_bytes(*b"KEVT"), 2, u32::MAX, 10, 20]));
    mdx.extend(chunk(b"EVTS", event));
    let mut shape = named_node("Sphere", 4);
    shape.extend(words(&[2, 0, 0, 0, 0]));
    mdx.extend(chunk(b"CLID", shape));
    let p = parse(&mdx).unwrap();
    assert_eq!(p.textures, ["Textures\\Footman.blp", ""]);
    assert_eq!(p.materials, [vec![0], vec![1, 0]]);
    assert_eq!(p.animations, [("Stand - 2".to_string(), 2.5)]);
    assert_eq!(p.nodes.iter().map(|n| (n.0, n.1.as_str())).collect::<Vec<_>>(), [(0, "Root"), (1, "Bone_Head"), (2, "Hand Right Ref"), (3, "SNDXABCD"), (4, "Sphere")]);
    assert_eq!(p.points, [(5, "Hand Right Ref".to_string())]);
}

#[test]
fn a_broken_one_is_none() {
    assert_eq!(parse(b"MDL"), None);
    assert_eq!(parse(b"MDLXBONE\xFF\xFF\xFF\x7F"), None);
    let mut short = b"MDLX".to_vec();
    short.extend(chunk(b"HELP", words(&[4, 0])));
    assert_eq!(parse(&short), None);
}

#[test]
fn a_node_is_found_by_a_part_of_its_name() {
    let of: Vec<(u32, String)> = [(0, "gutz00"), (7, "Bone_Head"), (9, "OverHead Ref"), (11, "Hand Right Ref")].map(|(n, s)| (n, s.to_string())).into();
    let find = |s: &str| named(&of, s);
    assert_eq!([find(""), find("head"), find("head ref"), find("hand right"), find("right hand"), find("tail")], [Some(0), Some(7), Some(9), Some(11), Some(11), None]);
}

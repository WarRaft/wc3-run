//! advapi32's CryptoAPI, what Storm's SFileAuthenticateArchive asks of it
//! (a weak signature: MD5 and RSA): a provider's context, MD5 hashes, a
//! PUBLICKEYBLOB imported, a signature verified (PKCS #1 v1.5, MD5's
//! DigestInfo, the signature's bytes little-endian as CryptoAPI keeps
//! them). Signing (no private keys here) says NTE_NO_KEY.

use super::*;
use md5::{Digest, Md5};

enum Obj {
    Provider,
    Hash(Md5),
    Key { n: Vec<u8>, e: u32 },
}

static OBJS: Mutex<Option<(u32, HashMap<u32, Obj>)>> = Mutex::new(None);

fn add(o: Obj) -> u32 {
    let mut t = OBJS.lock().unwrap();
    let (next, m) = t.get_or_insert_with(|| (0xC000, HashMap::new()));
    let h = *next;
    *next += 4;
    m.insert(h, o);
    h
}

fn with<R>(h: u32, f: impl FnOnce(&mut Obj) -> R) -> Option<R> {
    OBJS.lock().unwrap().as_mut()?.1.get_mut(&h).map(f)
}

fn remove(h: u32) -> bool {
    OBJS.lock().unwrap().as_mut().is_some_and(|t| t.1.remove(&h).is_some())
}

const NTE_BAD_SIGNATURE: u32 = 0x8009_0006;
const NTE_BAD_ALGID: u32 = 0x8009_0008;
const NTE_BAD_HASH: u32 = 0x8009_0002;
const NTE_BAD_KEY: u32 = 0x8009_0003;
const NTE_BAD_TYPE: u32 = 0x8009_000A;
const NTE_NO_KEY: u32 = 0x8009_000D;
const NTE_BAD_UID: u32 = 0x8009_0001;
const CALG_MD5: u32 = 0x8003;
/// CRYPT_DELETEKEYSET: the container deleted, no context made.
const DELETE_KEYSET: u32 = 0x10;

fn fail(e: u32) -> u64 {
    set_last_error(e);
    0
}

/// MD5's DigestInfo (PKCS #1): what's signed before the digest.
pub const MD5_INFO: [u8; 18] = [0x30, 0x20, 0x30, 0x0C, 0x06, 0x08, 0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x02, 0x05, 0x05, 0x00, 0x04, 0x10];

/// A PUBLICKEYBLOB (BLOBHEADER: type 6, version 2, an RSA algorithm;
/// RSAPUBKEY: "RSA1", the bits, the exponent; the modulus little-endian):
/// the modulus big-endian and the exponent.
pub fn public_key_blob(b: &[u8]) -> Option<(Vec<u8>, u32)> {
    let alg = u32::from_le_bytes(b.get(4..8)?.try_into().ok()?);
    if b[0] != 6 || alg & 0xE000 != 0x2000 && alg & 0xE000 != 0xA000 || b.get(8..12)? != b"RSA1" {
        return None;
    }
    let bits = u32::from_le_bytes(b.get(12..16)?.try_into().ok()?) as usize;
    let e = u32::from_le_bytes(b.get(16..20)?.try_into().ok()?);
    let mut n = b.get(20..20 + bits.div_ceil(8))?.to_vec();
    n.reverse();
    Some((n, e))
}

/// Whether `sig` (little-endian, as CryptoAPI takes it) is an RSA PKCS #1
/// v1.5 signature of the MD5 `digest` by (n, e).
pub fn verify_md5(n: &[u8], e: u32, digest: &[u8], sig: &[u8]) -> bool {
    use rsa::{BoxedUint, Pkcs1v15Sign, PublicKey};
    let Ok(key) = PublicKey::new_with_size_limits(BoxedUint::from_be_slice_vartime(n), BoxedUint::from_be_slice_vartime(&e.to_be_bytes()), 256..=16384) else {
        return false;
    };
    let mut s = sig.to_vec();
    s.reverse();
    let signed = [&MD5_INFO[..], digest].concat();
    key.verify(Pkcs1v15Sign::new_unprefixed(), &signed, &s).is_ok()
}

pub fn get(name: &str) -> Imp {
    match name {
        // (HCRYPTPROV*, container, provider, type, flags)
        "CryptAcquireContextA" => stdcall(5, |c| {
            if c.arg(4) & DELETE_KEYSET != 0 {
                return 1;
            }
            if c.arg(0) == 0 {
                return fail(87);
            }
            unsafe { mem::write_u32(c.arg(0), add(Obj::Provider)) };
            1
        }),
        "CryptReleaseContext" => stdcall(2, |c| if remove(c.arg(0)) { 1 } else { fail(NTE_BAD_UID) }),
        // (provider, algorithm, key, flags, HCRYPTHASH*)
        "CryptCreateHash" => stdcall(5, |c| {
            if !matches!(with(c.arg(0), |o| matches!(o, Obj::Provider)), Some(true)) {
                return fail(NTE_BAD_UID);
            }
            if c.arg(1) != CALG_MD5 {
                return fail(NTE_BAD_ALGID);
            }
            unsafe { mem::write_u32(c.arg(4), add(Obj::Hash(Md5::new()))) };
            1
        }),
        // (hash, data, length, flags)
        "CryptHashData" => stdcall(4, |c| {
            let data = unsafe { mem::slice(c.arg(1), c.arg(2)) };
            match with(c.arg(0), |o| match o {
                Obj::Hash(h) => {
                    h.update(data);
                    true
                }
                _ => false,
            }) {
                Some(true) => 1,
                _ => fail(NTE_BAD_HASH),
            }
        }),
        "CryptDestroyHash" => stdcall(1, |c| if remove(c.arg(0)) { 1 } else { fail(NTE_BAD_HASH) }),
        "CryptDestroyKey" => stdcall(1, |c| if remove(c.arg(0)) { 1 } else { fail(NTE_BAD_KEY) }),
        // (provider, blob, length, public key, flags, HCRYPTKEY*)
        "CryptImportKey" => stdcall(6, |c| {
            let blob = unsafe { mem::slice(c.arg(1), c.arg(2)) };
            match public_key_blob(blob) {
                Some((n, e)) => {
                    unsafe { mem::write_u32(c.arg(5), add(Obj::Key { n, e })) };
                    1
                }
                None => fail(NTE_BAD_TYPE),
            }
        }),
        // (hash, signature, length, key, description, flags)
        "CryptVerifySignatureA" => stdcall(6, |c| {
            let Some(key) = with(c.arg(3), |o| match o {
                Obj::Key { n, e } => Some((n.clone(), *e)),
                _ => None,
            })
            .flatten() else {
                return fail(NTE_BAD_KEY);
            };
            // The hash is finished by it: its digest from a copy.
            let Some(digest) = with(c.arg(0), |o| match o {
                Obj::Hash(h) => Some(h.clone().finalize().to_vec()),
                _ => None,
            })
            .flatten() else {
                return fail(NTE_BAD_HASH);
            };
            let sig = unsafe { mem::slice(c.arg(1), c.arg(2)) };
            if sig.len() != key.0.len() || !verify_md5(&key.0, key.1, &digest, sig) {
                return fail(NTE_BAD_SIGNATURE);
            }
            1
        }),
        // RtlGenRandom (a C runtime's rand_s, std::random_device): bytes of
        // the host's, by the keys it gives its hash tables.
        "SystemFunction036" => stdcall(2, |c| {
            use std::hash::{BuildHasher, RandomState};
            let v: Vec<u8> = (0..c.arg(1).div_ceil(8)).flat_map(|i| RandomState::new().hash_one(i).to_le_bytes()).take(c.arg(1) as usize).collect();
            unsafe { mem::write(c.arg(0), &v) };
            1
        }),
        "CryptSignHashA" => stdcall(6, |_| fail(NTE_NO_KEY)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
    }

    /// Windows' CryptoAPI (the Base provider, on the Windows VM) on these:
    /// the signature 1, a byte of it changed or of the message
    /// NTE_BAD_SIGNATURE. Ours the same.
    #[test]
    fn as_windows_verifies() {
        let (n, e) = public_key_blob(&unhex("0602000000a400005253413100020000010001000123dfc4aae523d7a92cf055223ce3d0fe7cd4e9ac88cce3fb32866b79f9c1494c54ad7d13861b3efa75cf8a133f5e8adf38e27d4b6636ec04d55aef9d9f32d0")).unwrap();
        let msg = unhex("e235f3c7c7df566f8e6e4dde456f5009bbf162b1df234e854c7c4430d6cdd6df17939090103c60c506a5c12dc2b9604b2e227100841c790488b4b484454952cfa395e136630215357e755d05def700ca5062b46ee0aa2fdd22045ca7e4f04615c780c5ec86166829c49cf1c8431ddfebae918f9e80a611b8be86706cb4fd368fc7a45647bcd74645b0b6e3c2189dfe7c6449aab70f70aeadd25e8d21643a31789898f7e5681e34ed62504a19cb57d616ea734249b5f7fcc88c996ecc83cf3cd7ef1f9f7bb9e35a24");
        let (good, bad) = (unhex("40ad8d9b97100c46565c1edefee3031b2cd34a0a7e23f547dd0277571c3bb6396680d81c2d9f7c55b8753c0c0c89b664d4332b2284b12eb082bd81192d9ab687"), unhex("40ad8d9b97100c46565c1fdefee3031b2cd34a0a7e23f547dd0277571c3bb6396680d81c2d9f7c55b8753c0c0c89b664d4332b2284b12eb082bd81192d9ab687"));
        let digest = |m: &[u8]| Md5::digest(m).to_vec();
        assert!(verify_md5(&n, e, &digest(&msg), &good));
        assert!(!verify_md5(&n, e, &digest(&msg), &bad));
        let mut other = msg.clone();
        other[0] ^= 1;
        assert!(!verify_md5(&n, e, &digest(&other), &good));
    }
}

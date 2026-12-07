use super::*;
use std::sync::atomic::Ordering::*;

/// A buffer of the host's with a field at an odd address.
fn odd() -> (Box<[u8; 16]>, usize) {
    let b = Box::new([0u8; 16]);
    let at = b.as_ptr() as usize + 1;
    (b, at)
}

#[test]
fn an_unaligned_field_does_what_an_atomic_does() {
    let (_b, at) = odd();
    let f = CsField::at(at);
    assert!(matches!(f, CsField::Unaligned(_)));
    f.store(u32::MAX, SeqCst);
    assert_eq!(f.load(SeqCst), u32::MAX);
    assert_eq!(f.fetch_add(1, SeqCst), u32::MAX);
    assert_eq!(f.load(SeqCst), 0);
    assert_eq!(f.compare_exchange(0, 7, SeqCst, SeqCst), Ok(0));
    assert_eq!(f.compare_exchange(0, 9, SeqCst, SeqCst), Err(7));
    assert_eq!(f.fetch_sub(2, SeqCst), 7);
    assert_eq!(f.load(SeqCst), 5);
    // Aligned: the atomic.
    let a = Box::new(std::sync::atomic::AtomicU32::new(3));
    assert!(matches!(CsField::at(&*a as *const _ as usize), CsField::Atomic(_)));
}

#[test]
fn an_unaligned_field_locks_and_publishes() {
    // A lock taken by a compare-and-swap on an unaligned field, as a
    // section's owner is; what it guards written without atomics.
    let (_b, at) = odd();
    struct Shared(std::cell::UnsafeCell<u64>);
    unsafe impl Sync for Shared {}
    let count = std::sync::Arc::new(Shared(std::cell::UnsafeCell::new(0)));
    let threads: Vec<_> = (1..=8u32)
        .map(|me| {
            let count = count.clone();
            std::thread::spawn(move || {
                let f = CsField::at(at);
                for _ in 0..20_000 {
                    while f.compare_exchange(0, me, SeqCst, SeqCst).is_err() {
                        std::hint::spin_loop();
                    }
                    unsafe { *count.0.get() += 1 };
                    f.store(0, SeqCst);
                }
            })
        })
        .collect();
    for t in threads {
        t.join().unwrap();
    }
    assert_eq!(unsafe { *count.0.get() }, 8 * 20_000);
}

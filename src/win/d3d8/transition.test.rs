use super::*;

const SIDE: u32 = 64;

/// A picture of its own colours everywhere.
fn made(device: &w::Device, queue: &w::Queue, rgb: impl Fn(u32, u32) -> [u8; 3]) -> w::TextureView {
    let tex = picture(device, "test", (SIDE, SIDE), w::TextureUsages::TEXTURE_BINDING | w::TextureUsages::COPY_DST);
    let px: Vec<u8> = (0..SIDE * SIDE).flat_map(|i| { let [r, g, b] = rgb(i % SIDE, i / SIDE); [b, g, r, 255] }).collect();
    queue.write_texture(tex.as_image_copy(), &px, w::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * SIDE), rows_per_image: None }, tex.size());
    tex.create_view(&Default::default())
}

fn read(device: &w::Device, queue: &w::Queue, tex: &w::Texture, mut enc: w::CommandEncoder) -> Vec<u8> {
    let b = device.create_buffer(&w::BufferDescriptor { label: None, size: (4 * SIDE * SIDE) as u64, usage: w::BufferUsages::COPY_DST | w::BufferUsages::MAP_READ, mapped_at_creation: false });
    enc.copy_texture_to_buffer(tex.as_image_copy(), w::TexelCopyBufferInfo { buffer: &b, layout: w::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * SIDE), rows_per_image: None } }, tex.size());
    queue.submit([enc.finish()]);
    b.slice(..).map_async(w::MapMode::Read, |r| r.unwrap());
    device.poll(w::PollType::wait_indefinitely()).unwrap();
    b.slice(..).get_mapped_range().unwrap().to_vec()
}

/// Every transition of the collection made on this machine's GPU: no
/// error, at its start the frozen picture, at its end the game's, the
/// right way up.
#[test]
fn every_transition_goes_from_one_picture_to_the_other() {
    let instance = w::Instance::new(w::InstanceDescriptor::new_without_display_handle());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&w::RequestAdapterOptions::default())) else {
        eprintln!("no GPU here: not checked");
        return;
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&w::DeviceDescriptor { required_limits: adapter.limits(), ..Default::default() })).unwrap();
    let errors = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let e = errors.clone();
    device.on_uncaptured_error(std::sync::Arc::new(move |x| e.lock().unwrap().push(x.to_string())));
    let a = |x: u32, y: u32| [255 - 2 * x as u8, 3 * y as u8, 40];
    let b = |x: u32, y: u32| [30, 3 * x as u8, 255 - 3 * y as u8];
    let (from, to) = (made(&device, &queue, a), made(&device, &queue, b));
    let all = gl_transitions::all();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let (bad, slowest) = (Mutex::new(Vec::new()), Mutex::new((std::time::Duration::ZERO, "")));
    let work = || {
        let out = picture(&device, "out", (SIDE, SIDE), DRAWN);
        let view = out.create_view(&Default::default());
        while let Some(t) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
            let s = Start { params: t.default_params(), seconds: 1.0, textures: Vec::new() };
            let at = Instant::now();
            let pipe = pipeline(&device, t);
            {
                let mut s = slowest.lock().unwrap();
                *s = (*s).max((at.elapsed(), t.name()));
            }
            let (uniforms, group) = bind(&device, &queue, &s, &from, &to);
            for (p, want) in [(0.0, &a as &dyn Fn(u32, u32) -> [u8; 3]), (1.0, &b)] {
                queue.write_buffer(&uniforms, 0, &s.params.uniform_buffer(p, 1.0).unwrap());
                let mut enc = device.create_command_encoder(&Default::default());
                whole(&mut enc, &view, &pipe, &group);
                let px = read(&device, &queue, &out, enc);
                // How far off a pixel is, over all of them.
                let off: u64 = px.chunks_exact(4).enumerate().map(|(i, c)| { let w = want(i as u32 % SIDE, i as u32 / SIDE); (0..3).map(|k| c[2 - k].abs_diff(w[k]) as u64).sum::<u64>() }).sum();
                let off = off as f64 / (3 * SIDE * SIDE) as f64;
                if off > 2.0 {
                    bad.lock().unwrap().push(format!("{} at {p}: {off:.1}", t.name()));
                }
            }
        }
    };
    std::thread::scope(|s| (0..6).for_each(|_| drop(s.spawn(work))));
    let mut bad = bad.into_inner().unwrap();
    bad.append(&mut errors.lock().unwrap());
    eprintln!("the slowest made: {slowest:?}");
    assert!(bad.is_empty(), "{} of {}:\n{}", bad.len(), gl_transitions::all().len(), bad.join("\n"));
}

#[test]
fn a_transition_ends() {
    assert_eq!([progress(0.0, 2.0), progress(1.0, 2.0), progress(9.0, 2.0), progress(0.0, 0.0)], [0.0, 0.5, 1.0, 1.0]);
}

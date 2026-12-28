//! BGRA -> NV12 (BT.709, ограниченный диапазон) с уменьшением. Отдельный пакет, чтобы собирать его с полной оптимизацией.

/// Размер видео: не выше 1440 строк, стороны чётные
pub fn fit(w: usize, h: usize, max_h: usize) -> (usize, usize) {
    let (mut a, mut b) = (w, h);
    if h > max_h { a = w * max_h / h; b = max_h }
    ((a & !1).max(2), (b & !1).max(2))
}

pub fn nv12(src: &[u8], stride: usize, sw: usize, sh: usize, out: &mut [u8], w: usize, h: usize) {
    assert!(stride >= sw * 4 && src.len() >= stride * (sh - 1) + sw * 4 && out.len() == w * h * 3 / 2 && w % 2 == 0 && h % 2 == 0);
    let xs: Vec<usize> = (0..w).map(|x| (x * sw / w) * 4).collect();
    let plain = sw == w;
    // при уменьшении в полтора раза и больше берём среднее двух соседних точек, иначе мелкий текст рябит
    let blend = sw * 2 >= w * 3;
    let (y_plane, uv_plane) = out.split_at_mut(w * h);
    let parts = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(1, 4);
    let band = (h / 2).div_ceil(parts) * 2;
    std::thread::scope(|s| {
        for (n, (ys, uvs)) in y_plane.chunks_mut(band * w).zip(uv_plane.chunks_mut(band / 2 * w)).enumerate() {
            let xs = &xs;
            s.spawn(move || {
                let mut rows = [vec![0u8; w * 4], vec![0u8; w * 4]];
                for (k, (yy, uv)) in ys.chunks_mut(w * 2).zip(uvs.chunks_mut(w)).enumerate() {
                    for j in 0..2 {
                        let line = ((n * band + k * 2 + j) * sh / h).min(sh - 1);
                        let r = &src[line * stride..line * stride + sw * 4];
                        let d = &mut rows[j];
                        if plain { d.copy_from_slice(r) } else {
                            for (o, &x) in d.chunks_exact_mut(4).zip(xs) {
                                let q = if blend { (x + 4).min(sw * 4 - 4) } else { x };
                                for c in 0..3 { o[c] = ((r[x + c] as u16 + r[q + c] as u16) / 2) as u8 }
                            }
                        }
                        for (o, p) in yy[j * w..(j + 1) * w].iter_mut().zip(d.chunks_exact(4)) {
                            *o = ((p[2] as i32 * 47 + p[1] as i32 * 157 + p[0] as i32 * 16 + 4224) >> 8) as u8;
                        }
                    }
                    let (a, b) = (&rows[0], &rows[1]);
                    for ((o, p), q) in uv.chunks_exact_mut(2).zip(a.chunks_exact(8)).zip(b.chunks_exact(8)) {
                        let m = |c: usize| (p[c] as i32 + p[c + 4] as i32 + q[c] as i32 + q[c + 4] as i32) / 4;
                        let (bl, g, r) = (m(0), m(1), m(2));
                        o[0] = ((-26 * r - 86 * g + 112 * bl + 32896) >> 8) as u8;
                        o[1] = ((112 * r - 102 * g - 10 * bl + 32896) >> 8) as u8;
                    }
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn solid(b: u8, g: u8, r: u8, sw: usize, sh: usize, w: usize, h: usize) -> (u8, u8, u8) {
        let src: Vec<u8> = [b, g, r, 255].repeat(sw * sh);
        let mut o = vec![0; w * h * 3 / 2];
        nv12(&src, sw * 4, sw, sh, &mut o, w, h);
        assert!(o[..w * h].iter().all(|v| *v == o[0]) && o[w * h..].chunks(2).all(|p| p == &o[w * h..w * h + 2]));
        (o[0], o[w * h], o[w * h + 1])
    }
    #[test] fn colors() {
        assert_eq!(solid(0, 0, 0, 64, 36, 64, 36), (16, 128, 128));
        let (y, u, v) = solid(255, 255, 255, 64, 36, 64, 36); assert!((234..=236).contains(&y) && (127..=129).contains(&u) && (127..=129).contains(&v), "{y} {u} {v}");
        let (y, _, v) = solid(0, 0, 255, 99, 77, 50, 38); assert!((62..=64).contains(&y) && v >= 238, "{y} {v}");
    }
    #[test] fn sizes() { assert_eq!(fit(3840, 2160, 1440), (2560, 1440)); assert_eq!(fit(1367, 769, 1440), (1366, 768)); assert_eq!(fit(3440, 1440, 1440), (3440, 1440)); }
    #[test] fn speed() {
        let src = vec![90u8; 1920 * 1080 * 4]; let mut o = vec![0; 1920 * 1080 * 3 / 2]; let t = std::time::Instant::now();
        for _ in 0..60 { nv12(&src, 7680, 1920, 1080, &mut o, 1920, 1080) } eprintln!("1080p: {:.2} мс на кадр", t.elapsed().as_secs_f32() * 1000.0 / 60.0);
    }
}

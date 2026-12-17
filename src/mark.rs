pub fn raster(n: usize) -> Vec<u8> {
    let mut outline = Vec::new();
    let mut a = [0.53, 0.045];
    for [b, c, d] in [
        [[0.585, 0.29], [0.22, 0.31], [0.19, 0.59]],
        [[0.17, 0.78], [0.31, 0.92], [0.47, 0.95]],
        [[0.32, 0.81], [0.43, 0.67], [0.55, 0.53]],
        [[0.53, 0.68], [0.75, 0.76], [0.57, 0.95]],
        [[0.86, 0.86], [0.91, 0.58], [0.73, 0.35]],
        [[0.74, 0.44], [0.70, 0.48], [0.66, 0.49]],
        [[0.69, 0.29], [0.64, 0.14], [0.53, 0.045]],
    ] {
        for k in 0..20 {
            let t = k as f32 / 20.;
            let s = 1. - t;
            let at = |i: usize| {
                a[i] * s * s * s + 3. * b[i] * s * s * t + 3. * c[i] * s * t * t + d[i] * t * t * t
            };
            outline.push((at(0), at(1)));
        }
        a = d;
    }
    let mut pixels = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        let mut coverage = vec![0u8; n];
        for sy in 0..4 {
            let yf = (y as f32 + (sy as f32 + 0.5) * 0.25) / n as f32;
            let mut crossings = Vec::new();
            for (&(x1, y1), &(x2, y2)) in outline.iter().zip(outline.iter().cycle().skip(1)) {
                if (y1 > yf) != (y2 > yf) {
                    crossings.push(x1 + (yf - y1) * (x2 - x1) / (y2 - y1));
                }
            }
            crossings.sort_by(f32::total_cmp);
            for pair in crossings.as_chunks::<2>().0 {
                for x in 0..n * 4 {
                    let xf = (x as f32 + 0.5) / (n * 4) as f32;
                    if xf >= pair[0] && xf < pair[1] {
                        coverage[x / 4] += 1;
                    }
                }
            }
        }
        for (x, count) in coverage.into_iter().enumerate() {
            let t = ((y as f32 + 0.4 * x as f32) / n as f32 - 0.18).clamp(0., 1.);
            pixels.extend([
                255,
                (190. - 143. * t) as u8,
                (62. - 31. * t) as u8,
                (count as u16 * 255 / 16) as u8,
            ]);
        }
    }
    pixels
}

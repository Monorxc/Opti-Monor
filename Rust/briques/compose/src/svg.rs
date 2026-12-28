//! Drawings written like in SVG: letters followed by numbers.

/// Each step of the drawing with its numbers. A leading fill rule (`F1`) is left out.
pub fn parts(d: &str) -> Vec<(char, Vec<f32>)> {
    let mut out: Vec<(char, Vec<f32>)> = vec![];
    let mut number = String::new();
    for c in d.chars().chain([' ']) {
        if c.is_ascii_digit() || c == '.' || c == '-' {
            number.push(c);
            continue;
        }
        if let (Ok(n), Some(last)) = (std::mem::take(&mut number).parse(), out.last_mut()) {
            last.1.push(n);
        }
        if c.is_ascii_alphabetic() {
            out.push((c, vec![]));
        }
    }
    out.retain(|p| p.0 != 'F');
    // Several curves or lines may follow one letter.
    out.into_iter()
        .flat_map(|(c, n)| {
            let each = match c {
                'C' => 6,
                'M' | 'L' => 2,
                _ => return vec![(c, n)],
            };
            n.chunks_exact(each).map(|n| (c, n.to_vec())).collect()
        })
        .collect()
}

/// Left, top, right and bottom of everything the drawing names. Curves may stay a little inside.
pub fn bounds(d: &str) -> (f32, f32, f32, f32) {
    let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    let mut last = (0.0, 0.0);
    let mut take = |x: f32, y: f32| b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
    for (c, n) in parts(d) {
        if c == 'C' {
            // Points on the curve, not its handles: those can lie far outside.
            for i in 0..=16 {
                let t = i as f32 / 16.0;
                let u = 1.0 - t;
                let at = |a: f32, i: usize| u * u * u * a + 3.0 * u * u * t * n[i] + 3.0 * u * t * t * n[i + 2] + t * t * t * n[i + 4];
                take(at(last.0, 0), at(last.1, 1));
            }
        }
        if let [.., x, y] = n[..] {
            take(x, y);
            last = (x, y);
        }
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn letters_and_numbers() {
        let p = parts("F1 M1,2 L3.5,-4 C1,1 2,2 3,3 4,4 5,5 6,6 Z");
        assert_eq!(p.iter().map(|p| p.0).collect::<String>(), "MLCCZ");
        assert_eq!(p[1].1, [3.5, -4.0]);
        assert_eq!(p[3].1, [4.0, 4.0, 5.0, 5.0, 6.0, 6.0]);
        assert_eq!(bounds("M1,2 L3.5,-4 L0,9"), (0.0, -4.0, 3.5, 9.0));
        let b = bounds("M0,0 C0,10 10,10 10,0");
        assert!((b.3 - 7.5).abs() < 0.01, "a curve does not reach its handles: {b:?}");
    }
}

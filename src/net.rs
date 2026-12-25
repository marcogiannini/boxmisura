//! La rete che riconosce gli elementi: MobileNetV2 con una piramide leggera, eseguita sul processore senza librerie.
//! È la stessa di `Net.kt` nella versione Android, con gli stessi pesi (`assets/riconoscimento.bin`).

/// Immagine a più canali: un piano di `h` x `w` numeri per canale, uno di seguito all'altro.
#[derive(Clone)]
pub struct Maps {
    pub c: usize,
    pub h: usize,
    pub w: usize,
    pub v: Vec<f32>,
}

impl Maps {
    pub fn new(c: usize, h: usize, w: usize) -> Self {
        Maps { c, h, w, v: vec![0.0; c * h * w] }
    }
    fn add(mut self, o: &Maps) -> Maps {
        self.v.iter_mut().zip(&o.v).for_each(|(a, b)| *a += b);
        self
    }
    fn up(&self) -> Maps {
        let mut r = Maps::new(self.c, self.h * 2, self.w * 2);
        let (w, rw) = (self.w, r.w);
        for (i, row) in r.v.chunks_mut(rw).enumerate() {
            let (c, y) = (i / (self.h * 2), i % (self.h * 2));
            let s = &self.v[(c * self.h + y / 2) * w..][..w];
            for (x, q) in s.iter().enumerate() {
                row[2 * x] = *q;
                row[2 * x + 1] = *q;
            }
        }
        r
    }
}

/// Convoluzione con la normalizzazione già incorporata; `act` applica il taglio tra 0 e 6.
struct Conv {
    i: usize,
    o: usize,
    k: usize,
    stride: usize,
    depthwise: bool,
    act: bool,
    w: Vec<f32>,
    b: Vec<f32>,
}

pub struct Net {
    layers: Vec<Conv>,
}

impl Net {
    pub fn new(mut d: &[u8]) -> Option<Net> {
        fn take<'a>(d: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
            let (a, b) = d.split_at_checked(n)?;
            *d = b;
            Some(a)
        }
        fn int(d: &mut &[u8]) -> Option<usize> {
            Some(u32::from_be_bytes(take(d, 4)?.try_into().ok()?) as usize)
        }
        fn floats(d: &mut &[u8], n: usize) -> Option<Vec<f32>> {
            Some(take(d, n * 4)?.as_chunks::<4>().0.iter().map(|b| f32::from_be_bytes(*b)).collect())
        }
        if int(&mut d)? != 0x424F_584D {
            return None;
        }
        let n = int(&mut d)?;
        let mut layers = Vec::new();
        for _ in 0..n {
            let (i, o) = (int(&mut d)?, int(&mut d)?);
            let f = take(&mut d, 4)?;
            let (k, stride, depthwise, act) = (f[0] as usize, f[1] as usize, f[2] != 0, f[3] != 0);
            let scale = floats(&mut d, o)?;
            let b = floats(&mut d, o)?;
            let per = if depthwise { 1 } else { i } * k * k;
            let w = take(&mut d, o * per)?.iter().enumerate().map(|(n, q)| *q as i8 as f32 * scale[n / per]).collect();
            layers.push(Conv { i, o, k, stride, depthwise, act, w, b });
        }
        Some(Net { layers })
    }

    /// Restituisce la mappa delle classi e quella delle distanze dai lati, a un quarto della dimensione di `x`.
    pub fn run(&self, x: &Maps) -> (Maps, Maps) {
        assert!(x.w.is_multiple_of(32) && x.h.is_multiple_of(32));
        let mut it = self.layers.iter();
        let mut next = || it.next().expect("strati");
        let mut t = conv(&conv(&conv(x, next()), next()), next());
        let mut taps = Vec::new();
        for block in 2..=17 {
            let (expand, depth, project) = (next(), next(), next());
            let r = conv(&inverted(&t, expand, depth), project);
            t = if depth.stride == 1 && r.c == t.c { r.add(&t) } else { r };
            if matches!(block, 3 | 6 | 13) {
                taps.push(t.clone());
            }
        }
        // Nel file seguono le riduzioni di 1/32, 1/16, 1/8 e 1/4.
        let top = conv(&t, next());
        let side: Vec<Maps> = taps.iter().rev().map(|m| conv(m, next())).collect();
        let mut separable = |m: &Maps| conv(&conv(m, next()), next());
        let mut p = separable(&top);
        for s in &side {
            p = separable(&p.up().add(s));
        }
        let c = separable(&p);
        let n = self.layers.len();
        let classes = conv(&c, &self.layers[n - 6]);
        let l = &self.layers[n - 5..];
        let b = l[..4].iter().fold(p, |m, k| conv(&m, k));
        (classes, conv(&b, &l[4]))
    }
}

/// Divide i canali di `out` tra i processori: `f(canale, piano)`.
fn parallel(out: &mut Maps, f: impl Fn(usize, &mut [f32]) + Sync) {
    let plane = out.h * out.w;
    let n = std::thread::available_parallelism().map_or(2, |n| n.get()).min(16);
    let per = out.c.div_ceil(n);
    std::thread::scope(|s| {
        for (t, part) in out.v.chunks_mut(per * plane).enumerate() {
            let f = &f;
            s.spawn(move || part.chunks_mut(plane).enumerate().for_each(|(i, p)| f(t * per + i, p)));
        }
    });
}

fn conv(a: &Maps, l: &Conv) -> Maps {
    let mut r = Maps::new(l.o, a.h.div_ceil(l.stride), a.w.div_ceil(l.stride));
    let n = a.h * a.w;
    parallel(&mut r, |o, out| {
        if l.depthwise {
            window(&a.v[o * n..][..n], a.h, a.w, &l.w[o * 9..][..9], l.stride, out);
        } else if l.k == 1 {
            pointwise(a, l, o, out);
        } else {
            for i in 0..l.i {
                window(&a.v[i * n..][..n], a.h, a.w, &l.w[(o * l.i + i) * 9..][..9], l.stride, out);
            }
        }
        finish(out, l.b[o], l.act);
    });
    r
}

/// Espansione e convoluzione per canale insieme: così il piano espanso, molto grande, non va tenuto in memoria.
fn inverted(a: &Maps, e: &Conv, l: &Conv) -> Maps {
    let mut r = Maps::new(l.o, a.h.div_ceil(l.stride), a.w.div_ceil(l.stride));
    parallel(&mut r, |o, out| {
        let mut tmp = vec![0.0; a.h * a.w];
        pointwise(a, e, o, &mut tmp);
        finish(&mut tmp, e.b[o], true);
        window(&tmp, a.h, a.w, &l.w[o * 9..][..9], l.stride, out);
        finish(out, l.b[o], l.act);
    });
    r
}

fn finish(v: &mut [f32], bias: f32, act: bool) {
    if act {
        v.iter_mut().for_each(|x| *x = (*x + bias).clamp(0.0, 6.0));
    } else {
        v.iter_mut().for_each(|x| *x += bias);
    }
}

fn pointwise(a: &Maps, l: &Conv, o: usize, out: &mut [f32]) {
    let n = a.h * a.w;
    let w = &l.w[o * l.i..][..l.i];
    // A tratti brevi, che restano nella memoria veloce del processore.
    for (t, d) in out.chunks_mut(2048).enumerate() {
        let len = d.len();
        let src = |i: usize| &a.v[i * n + t * 2048..][..len];
        let (four, rest) = w.as_chunks::<4>();
        for (j, q) in four.iter().enumerate() {
            let (s0, s1, s2, s3) = (src(j * 4), src(j * 4 + 1), src(j * 4 + 2), src(j * 4 + 3));
            for k in 0..len {
                d[k] += q[0] * s0[k] + q[1] * s1[k] + q[2] * s2[k] + q[3] * s3[k];
            }
        }
        for (j, q) in rest.iter().enumerate() {
            d.iter_mut().zip(src(four.len() * 4 + j)).for_each(|(d, s)| *d += q * s);
        }
    }
}

/// Somma in `out` la convoluzione 3x3 di un piano, con un bordo di zeri.
fn window(x: &[f32], h: usize, w: usize, k: &[f32], stride: usize, out: &mut [f32]) {
    let ow = w.div_ceil(stride);
    for (y, d) in out.chunks_mut(ow).enumerate() {
        for dy in 0..3 {
            let sy = y * stride + dy;
            if sy < 1 || sy > h {
                continue;
            }
            let s = &x[(sy - 1) * w..][..w];
            let (a, b, c) = (k[dy * 3], k[dy * 3 + 1], k[dy * 3 + 2]);
            d[0] += b * s[0] + if w > 1 { c * s[1] } else { 0.0 };
            let last = if (ow - 1) * stride + 1 >= w { ow - 1 } else { ow };
            if stride == 1 {
                for (d, s) in d[1..last].iter_mut().zip(s.windows(3)) {
                    *d += a * s[0] + b * s[1] + c * s[2];
                }
            } else {
                for (i, d) in d.iter_mut().enumerate().take(last).skip(1) {
                    let p = i * stride;
                    *d += a * s[p - 1] + b * s[p] + c * s[p + 1];
                }
            }
            if last < ow && last > 0 {
                let p = last * stride;
                d[last] += a * s[p - 1] + b * s[p];
            }
        }
    }
}

use d1ref::d1_reference::*;
use std::time::Instant;
fn main() {
    let t = CmaxTable::global();
    let px = |l: f32, h: f32, k: f32| { let c = k * t.lookup(l, h); (oklch_to_rec2020([l, c, h]), c) };
    for (name, h, k) in [("low chroma 0.3*Cmax, hue 200", 200.0, 0.3), ("high chroma 0.9*Cmax, hue 200", 200.0, 0.9), ("0.3*Cmax, skin hue 55", 55.0, 0.3), ("at gamut boundary 1.0*Cmax", 200.0, 1.0)] {
        let (p, c) = px(0.6, h, k);
        let g = rec2020_to_oklch(d1_pixel(p, 0.0, 100.0, t))[1] / c;
        println!("vibrance +100, {name:<32} Cmax={:.4}  C={:.4}  gain={:.4}", t.lookup(0.6,h), c, g);
    }
    let (p, c) = px(0.6, 200.0, 0.5);
    for s in [-100.0, -50.0, 0.0, 50.0, 100.0] {
        let o = d1_pixel(p, s, 0.0, t); println!("saturation {s:>6}: C {:.4} -> {:.4}", c, rec2020_to_oklch(o)[1]);
    }
    println!("gray 0.18 sat+100 vib+100 -> {:?}", d1_pixel([0.18,0.18,0.18], 100.0, 100.0, t));
    let mut worst = 0.0f32; let mut s = 12345u64;
    for _ in 0..2000 { s ^= s<<13; s ^= s>>7; s ^= s<<17; let l=0.1+0.8*((s>>40) as f32/16777216.0); s ^= s<<13; s ^= s>>7; s ^= s<<17; let h=360.0*((s>>40) as f32/16777216.0);
        worst = worst.max((cmax_search(l,h)-t.lookup(l,h)).abs()); }
    println!("worst off-grid Cmax error: {worst:.4} (Cmax range ~0..0.32)");
    println!("Cmax sample: L=0.5 h=0/90/180/270 -> {:.3} {:.3} {:.3} {:.3}", t.lookup(0.5,0.0), t.lookup(0.5,90.0), t.lookup(0.5,180.0), t.lookup(0.5,270.0));
    // throughput
    let n = 4_000_000usize; let mut acc = 0.0f32; let t0 = Instant::now();
    for i in 0..n { let f = (i % 1000) as f32 / 1000.0; let o = d1_pixel([0.1+0.5*f, 0.2+0.3*f, 0.5-0.3*f], 40.0, 40.0, t); acc += o[0]; }
    let dt = t0.elapsed().as_secs_f64(); println!("throughput: {:.1} MP/s single thread (acc {acc:.1})", n as f64 / dt / 1e6);
}

use std::time::Instant;

use riftvault::vault::crypto::derive_key;
use riftvault::vault::format::{
    KdfHeader, DEFAULT_ITERATIONS, DEFAULT_MEMORY_KIB, DEFAULT_PARALLELISM,
};

fn main() {
    let mut kdf = KdfHeader::new_default();
    kdf.memory_kib = DEFAULT_MEMORY_KIB;
    kdf.iterations = DEFAULT_ITERATIONS;
    kdf.parallelism = DEFAULT_PARALLELISM;
    let mut times = Vec::new();
    for _ in 0..5 {
        let t = Instant::now();
        let key = derive_key("benchmark-sem-segredo", &kdf).unwrap();
        let ms = t.elapsed().as_millis();
        std::hint::black_box(key);
        times.push(ms);
    }
    times.sort_unstable();
    println!(
        "m={} MiB t={} p={} n={} min={}ms mediana={}ms max={}ms",
        DEFAULT_MEMORY_KIB / 1024,
        DEFAULT_ITERATIONS,
        DEFAULT_PARALLELISM,
        times.len(),
        times[0],
        times[times.len() / 2],
        times[times.len() - 1]
    );
}

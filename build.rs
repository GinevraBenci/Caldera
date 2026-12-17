#[path = "src/mark.rs"]
mod mark;
use std::{env, fs, io, path::PathBuf};

fn resource(out: &mut Vec<u8>, kind: u16, id: u16, bytes: &[u8]) {
    out.extend((bytes.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    for x in [65535, kind, 65535, id, 0, 0, 0x1030, 0, 0, 0, 0, 0] {
        out.extend(x.to_le_bytes());
    }
    out.extend(bytes);
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
}

fn main() -> io::Result<()> {
    println!("cargo:rerun-if-changed=src/mark.rs");
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return Ok(());
    }
    let mut res = Vec::new();
    resource(&mut res, 0, 0, &[]);
    res[20..22].fill(0);
    let mut group = vec![0, 0, 1, 0, 5, 0];
    for (i, n) in [16usize, 24, 32, 48, 128].into_iter().enumerate() {
        let id = i as u16 + 1;
        let mut dib = Vec::new();
        for v in [40, n as u32, n as u32 * 2, 0x200001, 0, 0, 0, 0, 0, 0] {
            dib.extend(v.to_le_bytes());
        }
        let rgba = mark::raster(n);
        for row in rgba.chunks_exact(n * 4).rev() {
            for c in row.as_chunks::<4>().0.iter() {
                dib.extend([c[2], c[1], c[0], c[3]]);
            }
        }
        dib.resize(dib.len() + n.div_ceil(32) * 4 * n, 0);
        resource(&mut res, 3, id, &dib);
        group.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        group.extend((dib.len() as u32).to_le_bytes());
        group.extend(id.to_le_bytes());
    }
    resource(&mut res, 14, 1, &group);
    let file = PathBuf::from(
        env::var_os("OUT_DIR").ok_or_else(|| io::Error::other("No output directory"))?,
    )
    .join("caldera.res");
    fs::write(&file, res)?;
    println!("cargo:rustc-link-arg-bins={}", file.display());
    Ok(())
}

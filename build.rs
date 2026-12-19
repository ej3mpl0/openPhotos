use ico::{IconDir, IconDirEntry, IconImage, ResourceType};
use std::{env, fs::File, path::PathBuf};

// Render the mark in the build step, including the small Explorer and taskbar sizes.
fn sample(x: f32, y: f32) -> [u8; 4] {
    let dx = (x - 16.).abs();
    let dy = (y - 16.).abs();
    if (dx - 8.).max(0.).hypot((dy - 8.).max(0.)) > 7.7 {
        return [0; 4];
    }
    let mix = |a: [u8; 3], b: [u8; 3], t: f32| {
        let channel =
            |i: usize| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t.clamp(0., 1.)) as u8;
        [channel(0), channel(1), channel(2), 255]
    };
    // Two overlapping peaks and a sun. Keep each silhouette legible at 16 px.
    let peak = |d: f32| (d * d + 1.6).sqrt();
    if y > 14. + peak(x - 8.6) * 0.86 {
        return mix([119, 255, 219], [16, 166, 196], (x + y - 19.) / 35.);
    }
    if y > 8.6 + peak(x - 22.1) * 1.03 {
        return mix([34, 111, 205], [29, 40, 114], (26. - x + y - 12.) / 23.);
    }
    if (x - 8.7).hypot(y - 8.4) < 3.65 {
        return [255, 255, 239, 255];
    }
    mix([68, 161, 255], [142, 255, 227], (12. - x * 0.42 + y) / 30.)
}

fn main() {
    println!("cargo:rerun-if-changed=assets/openphotos.manifest");
    println!("cargo:rerun-if-changed=build.rs");
    let icon = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("openphotos.ico");
    let mut images = IconDir::new(ResourceType::Icon);
    for size in [16, 20, 24, 32, 40, 44, 48, 50, 64, 128, 150, 256, 300] {
        let mut pixels = Vec::new();
        for y in 0..size {
            for x in 0..size {
                let mut rgba = [0u32; 4];
                for j in 0..4 {
                    for i in 0..4 {
                        let p = |v, d| (v as f32 + (d as f32 + 0.5) * 0.25) * 32. / size as f32;
                        let color = sample(p(x, i), p(y, j));
                        for c in 0..4 {
                            rgba[c] += color[c] as u32;
                        }
                    }
                }
                for v in &rgba[..3] {
                    pixels.push((v * 255 / rgba[3].max(1)) as u8);
                }
                pixels.push((rgba[3] / 16) as u8);
            }
        }
        if size == 64 {
            let mut bgra = pixels.clone();
            for px in bgra.chunks_exact_mut(4) {
                px.swap(0, 2);
                let a = px[3] as u16;
                for v in &mut px[..3] {
                    *v = ((*v as u16 * a + 127) / 255) as u8;
                }
            }
            std::fs::write(icon.with_extension("bgra"), bgra).unwrap();
        }
        let image = IconImage::from_rgba_data(size, size, pixels);
        if matches!(size, 44 | 50 | 150 | 300) {
            let output = icon.with_file_name(format!("OpenPhotos-{size}.png"));
            image.write_png(File::create(output).unwrap()).unwrap();
        } else {
            images.add_entry(IconDirEntry::encode(&image).unwrap());
        }
    }
    images.write(File::create(&icon).unwrap()).unwrap();
    winresource::WindowsResource::new()
        .set_language(0x0409) // English (United States)
        .set_icon(icon.to_str().unwrap())
        .set_manifest_file("assets/openphotos.manifest")
        .set("ProductName", "OpenPhotos")
        .set("FileDescription", "OpenPhotos · Photos and videos")
        .set("OriginalFilename", "OpenPhotos.exe")
        .set("InternalName", "OpenPhotos")
        .compile()
        .expect("Windows SDK (rc.exe)");
}

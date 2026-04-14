use std::{fs, io::BufWriter, path::Path};

use ico::{IconDir, IconDirEntry, IconImage, ResourceType};
use tiny_skia::{Pixmap, Transform};
use usvg::{Options, Tree};

const SVG_PATH: &str = "assets/git.svg";
const PNG_PATH: &str = "assets/app.png";
const ICO_PATH: &str = "assets/app.ico";
const ICON_SIZES: [u32; 6] = [16, 32, 48, 64, 128, 256];

fn main() {
    println!("cargo:rerun-if-changed={SVG_PATH}");

    generate_icon_assets().expect("failed to generate icon assets from assets/git.svg");

    #[cfg(target_os = "windows")]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon(ICO_PATH)
            .set_icon_with_id(ICO_PATH, "tray-default");
        res.compile().expect("failed to compile Windows resources");
    }
}

fn generate_icon_assets() -> Result<(), Box<dyn std::error::Error>> {
    let svg = fs::read_to_string(SVG_PATH)?;
    let tree = Tree::from_str(&svg, &Options::default())?;

    write_png(&tree, 256, Path::new(PNG_PATH))?;
    write_ico(&tree, Path::new(ICO_PATH))?;
    Ok(())
}

fn write_png(tree: &Tree, size: u32, output: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let pixels = render_rgba(tree, size)?;
    let image = image::RgbaImage::from_raw(size, size, pixels)
        .ok_or("failed to construct PNG buffer from rendered icon")?;
    image.save(output)?;
    Ok(())
}

fn write_ico(tree: &Tree, output: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut dir = IconDir::new(ResourceType::Icon);
    for size in ICON_SIZES {
        let pixels = render_rgba(tree, size)?;
        let image = IconImage::from_rgba_data(size, size, pixels);
        dir.add_entry(IconDirEntry::encode(&image)?);
    }

    let file = fs::File::create(output)?;
    dir.write(BufWriter::new(file))?;
    Ok(())
}

fn render_rgba(tree: &Tree, size: u32) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let icon_size = tiny_skia::IntSize::from_wh(size, size).ok_or("invalid icon size")?;
    let mut pixmap = Pixmap::new(size, size).ok_or("failed to allocate pixmap")?;
    let source = tree.size().to_int_size();
    let transform = Transform::from_scale(
        icon_size.width() as f32 / source.width() as f32,
        icon_size.height() as f32 / source.height() as f32,
    );

    resvg::render(tree, transform, &mut pixmap.as_mut());
    Ok(pixmap.data().to_vec())
}

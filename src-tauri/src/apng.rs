use crate::store::default_output_dir;
use base64::Engine;
use flate2::{write::ZlibEncoder, Compression};
use image::{imageops, ImageEncoder, Rgba, RgbaImage};
use serde::Serialize;
use std::collections::VecDeque;
use std::fs;
use std::io::Write;
use std::path::Path;
use uuid::Uuid;

const PNG_SIG: &[u8] = b"\x89PNG\r\n\x1a\n";
const MAX_SIDE: u32 = 1600;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedImage {
    pub path: String,
    pub data_url: String,
}

pub(crate) fn decode_data_url(input: &str) -> Result<RgbaImage, String> {
    let raw = if let Some((_, b64)) = input.split_once("base64,") {
        base64::engine::general_purpose::STANDARD
            .decode(b64.trim())
            .map_err(|e| format!("图片解码失败：{e}"))?
    } else {
        base64::engine::general_purpose::STANDARD
            .decode(input.trim())
            .or_else(|_| fs::read(input.trim()))
            .map_err(|e| format!("读取图片失败：{e}"))?
    };
    let img = image::load_from_memory(&raw).map_err(|e| format!("解析图片失败：{e}"))?;
    Ok(strip_metadata(img.to_rgba8()))
}

fn strip_metadata(mut img: RgbaImage) -> RgbaImage {
    for px in img.pixels_mut() {
        px.0[0] &= 0xFE;
        px.0[1] &= 0xFE;
        px.0[2] &= 0xFE;
        px.0[3] = if px.0[3] < 16 { 0 } else { 255 };
        if px.0[3] == 0 {
            px.0[0] = 255;
            px.0[1] = 255;
            px.0[2] = 255;
        }
    }
    img
}

fn is_knockout_bg(px: [u8; 4], white_thr: u8, allow_black: bool) -> bool {
    let [r, g, b, a] = px;
    if a < 16 {
        return true;
    }
    if r >= white_thr && g >= white_thr && b >= white_thr {
        return true;
    }
    allow_black && r <= 8 && g <= 8 && b <= 8
}

fn knockout_edge(mut img: RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    if w < 2 || h < 2 {
        return img;
    }
    let corners = [
        img.get_pixel(0, 0).0,
        img.get_pixel(w - 1, 0).0,
        img.get_pixel(0, h - 1).0,
        img.get_pixel(w - 1, h - 1).0,
    ];
    if !corners.iter().any(|c| is_knockout_bg(*c, 248, true)) {
        return img;
    }
    let allow_black = corners.iter().any(|c| c[0] <= 8 && (c[3] < 16 || (c[1] <= 8 && c[2] <= 8)));
    let mut visited = vec![0u8; (w as usize) * (h as usize)];
    let mut q = VecDeque::new();
    let push = |img: &RgbaImage, visited: &mut [u8], q: &mut VecDeque<(u32, u32)>, x: u32, y: u32| {
        let i = y as usize * w as usize + x as usize;
        if visited[i] != 0 {
            return;
        }
        if !is_knockout_bg(img.get_pixel(x, y).0, 248, allow_black) {
            return;
        }
        visited[i] = 1;
        q.push_back((x, y));
    };
    for x in 0..w {
        push(&img, &mut visited, &mut q, x, 0);
        push(&img, &mut visited, &mut q, x, h - 1);
    }
    for y in 0..h {
        push(&img, &mut visited, &mut q, 0, y);
        push(&img, &mut visited, &mut q, w - 1, y);
    }
    while let Some((x, y)) = q.pop_front() {
        img.put_pixel(x, y, Rgba([255, 255, 255, 0]));
        if x > 0 {
            push(&img, &mut visited, &mut q, x - 1, y);
        }
        if x + 1 < w {
            push(&img, &mut visited, &mut q, x + 1, y);
        }
        if y > 0 {
            push(&img, &mut visited, &mut q, x, y - 1);
        }
        if y + 1 < h {
            push(&img, &mut visited, &mut q, x, y + 1);
        }
    }
    img
}

fn data_url_png(img: &RgbaImage) -> Result<String, String> {
    let bytes = encode_png(img)?;
    Ok(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

fn sanitize_filename(raw: &str, ext: &str) -> String {
    let base = raw.trim().rsplit(['/', '\\']).next().unwrap_or(raw.trim());
    let stem = base
        .trim_end_matches(".png")
        .trim_end_matches(".PNG")
        .trim_end_matches(".gif")
        .trim_end_matches(".GIF");
    let cleaned: String = stem
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let cleaned = cleaned.trim_matches(|c: char| c == ' ' || c == '.' || c == '_');
    let stem = if cleaned.is_empty() { "image" } else { cleaned };
    format!("{stem}{ext}")
}

fn parse_color(value: &str) -> [u8; 4] {
    let raw = value.trim().trim_start_matches('#');
    let hex = if raw.len() == 3 {
        raw.chars().flat_map(|c| [c, c]).collect::<String>()
    } else {
        raw.to_string()
    };
    if hex.len() >= 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&hex[0..2], 16),
            u8::from_str_radix(&hex[2..4], 16),
            u8::from_str_radix(&hex[4..6], 16),
        ) {
            return [r, g, b, 255];
        }
    }
    [255, 255, 255, 255]
}

fn limit_side(img: RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    let m = w.max(h);
    if m <= MAX_SIDE {
        return img;
    }
    let scale = MAX_SIDE as f32 / m as f32;
    imageops::resize(
        &img,
        (w as f32 * scale).round().max(1.0) as u32,
        (h as f32 * scale).round().max(1.0) as u32,
        imageops::FilterType::Triangle,
    )
}

fn fit_contain(img: &RgbaImage, tw: u32, th: u32, bg: [u8; 4]) -> RgbaImage {
    let (iw, ih) = img.dimensions();
    let mut canvas = RgbaImage::from_pixel(tw, th, Rgba(bg));
    if iw == 0 || ih == 0 {
        return canvas;
    }
    let scale = (tw as f32 / iw as f32).min(th as f32 / ih as f32);
    let nw = (iw as f32 * scale).round().max(1.0) as u32;
    let nh = (ih as f32 * scale).round().max(1.0) as u32;
    let resized = imageops::resize(img, nw, nh, imageops::FilterType::Triangle);
    imageops::overlay(&mut canvas, &resized, ((tw - nw) / 2) as i64, ((th - nh) / 2) as i64);
    canvas
}

fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(12 + data.len());
    buf.extend_from_slice(&(data.len() as u32).to_be_bytes());
    buf.extend_from_slice(kind);
    buf.extend_from_slice(data);
    let mut hasher = crc32fast::Hasher::new();
    hasher.update(kind);
    hasher.update(data);
    buf.extend_from_slice(&hasher.finalize().to_be_bytes());
    buf
}

fn filter_rows(img: &RgbaImage) -> Vec<u8> {
    let (w, h) = img.dimensions();
    let row = w as usize * 4;
    let mut out = vec![0u8; (row + 1) * h as usize];
    let raw = img.as_raw();
    for y in 0..h as usize {
        let o = y * (row + 1);
        out[o] = 0;
        out[o + 1..o + 1 + row].copy_from_slice(&raw[y * row..(y + 1) * row]);
    }
    out
}

fn zlib_bytes(data: &[u8], level: u32) -> Result<Vec<u8>, String> {
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::new(level.clamp(1, 9)));
    enc.write_all(data).map_err(|e| e.to_string())?;
    enc.finish().map_err(|e| e.to_string())
}

fn split_chunks(kind: &[u8; 4], data: &[u8], with_seq: bool, mut seq: u32, split: usize) -> (Vec<Vec<u8>>, u32) {
    let split = split.max(4096);
    let mut parts = Vec::new();
    let src = if data.is_empty() { &[0u8; 0][..] } else { data };
    let mut i = 0;
    while i < src.len() || parts.is_empty() {
        let piece = &src[i..(i + split).min(src.len())];
        let payload = if with_seq {
            let mut v = seq.to_be_bytes().to_vec();
            v.extend_from_slice(piece);
            seq += 1;
            v
        } else {
            piece.to_vec()
        };
        parts.push(png_chunk(kind, &payload));
        if src.is_empty() {
            break;
        }
        i += split;
        if i >= src.len() {
            break;
        }
    }
    (parts, seq)
}

const DIGITS: [[u8; 7]; 10] = [
    [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
    [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
    [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111],
    [0b01110, 0b10001, 0b00001, 0b00110, 0b00001, 0b10001, 0b01110],
    [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
    [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
    [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
    [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
    [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
    [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
];

fn stamp_serial(img: &mut RgbaImage, serial: &str) {
    let digits: Vec<usize> = serial
        .bytes()
        .filter(|b| b.is_ascii_digit())
        .take(3)
        .map(|b| (b - b'0') as usize)
        .collect();
    if digits.is_empty() {
        return;
    }
    let scale: i32 = 2;
    let gap: i32 = 2;
    let margin: i32 = 8;
    let dw = 5 * scale;
    let dh = 7 * scale;
    let total = digits.len() as i32 * dw + (digits.len() as i32 - 1) * gap;
    let (w, h) = img.dimensions();
    if w < (total + margin) as u32 || h < (dh + margin) as u32 {
        return;
    }
    let x0 = w as i32 - margin - total;
    let y0 = h as i32 - margin - dh;
    let paint = |img: &mut RgbaImage, ox: i32, oy: i32, color: Rgba<u8>| {
        for (i, digit) in digits.iter().enumerate() {
            let glyph = DIGITS[*digit];
            let gx = x0 + i as i32 * (dw + gap) + ox;
            for row in 0..7i32 {
                for col in 0..5i32 {
                    if glyph[row as usize] & (1 << (4 - col as usize)) == 0 {
                        continue;
                    }
                    for sy in 0..scale {
                        for sx in 0..scale {
                            let x = gx + col * scale + sx;
                            let y = y0 + oy + row * scale + sy;
                            if x >= 0 && y >= 0 && (x as u32) < w && (y as u32) < h {
                                img.put_pixel(x as u32, y as u32, color);
                            }
                        }
                    }
                }
            }
        }
    };
    for oy in -1..=1 {
        for ox in -1..=1 {
            if ox != 0 || oy != 0 {
                paint(img, ox, oy, Rgba([0, 0, 0, 255]));
            }
        }
    }
    paint(img, 0, 0, Rgba([255, 255, 255, 255]));
}

fn entropy_rng(serial: Option<&str>) -> GrainRng {
    let tick = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0xA5A5_5A5A);
    let mut seed = tick ^ 0x9E37_79B9_7F4A_7C15;
    if let Some(code) = serial {
        for b in code.bytes() {
            seed = seed.wrapping_mul(0x100_0000_01B3).wrapping_add(b as u64);
        }
    }
    GrainRng(seed | 1)
}

fn salt_image(img: &mut RgbaImage, rng: &mut GrainRng) {
    let mut bias = (rng.next_u32() % 7) as i16 + 1;
    if rng.next_u32() % 2 == 0 {
        bias = -bias;
    }
    let (w, h) = img.dimensions();
    for px in img.pixels_mut() {
        if px.0[3] < 16 {
            continue;
        }
        for c in 0..3 {
            px.0[c] = (px.0[c] as i16 + bias).clamp(0, 255) as u8;
        }
    }
    let step = 5u32;
    for y in (0..h).step_by(step as usize) {
        for x in (0..w).step_by(step as usize) {
            let px = img.get_pixel_mut(x, y);
            if px.0[3] < 16 {
                continue;
            }
            for c in 0..3 {
                let delta = (rng.next_u32() % 5) as i16 - 2;
                px.0[c] = (px.0[c] as i16 + delta).clamp(0, 255) as u8;
            }
        }
    }
}

fn static_png_prefix(rng: &mut GrainRng) -> Vec<Vec<u8>> {
    let mut phys = Vec::with_capacity(9);
    let ppm = 2400 + (rng.next_u32() % 800);
    phys.extend_from_slice(&ppm.to_be_bytes());
    phys.extend_from_slice(&ppm.to_be_bytes());
    phys.push(1);
    vec![
        png_chunk(b"sRGB", &[0]),
        png_chunk(b"gAMA", &45455u32.to_be_bytes()),
        png_chunk(b"pHYs", &phys),
    ]
}

fn random_text_chunk(rng: &mut GrainRng) -> Vec<u8> {
    let mut payload = Vec::with_capacity(28);
    for _ in 0..8 {
        payload.push(b'a' + (rng.next_u32() % 26) as u8);
    }
    payload.push(0);
    for _ in 0..16 {
        payload.push(33 + (rng.next_u32() % 94) as u8);
    }
    png_chunk(b"tEXt", &payload)
}

fn write_apng(cover: &RgbaImage, frames: &[RgbaImage], delay_num: u16, delay_den: u16, serial: Option<&str>) -> Result<Vec<u8>, String> {
    if frames.is_empty() {
        return Err("至少需要 1 张真图".into());
    }
    let (w, h) = frames[0].dimensions();
    let mut cover = if cover.dimensions() == (w, h) {
        cover.clone()
    } else {
        imageops::resize(cover, w, h, imageops::FilterType::Nearest)
    };
    let mut frames = frames.to_vec();
    let serial = serial.map(str::trim).filter(|s| !s.is_empty());
    let mut rng = entropy_rng(serial);
    salt_image(&mut cover, &mut rng);
    for frame in &mut frames {
        if frame.dimensions() != (w, h) {
            return Err("动画帧尺寸必须一致".into());
        }
        salt_image(frame, &mut rng);
    }
    if let Some(code) = serial {
        stamp_serial(&mut cover, code);
        for frame in &mut frames {
            stamp_serial(frame, code);
        }
    }
    let mut twin = None;
    if frames.len() == 1 {
        let mut extra = frames[0].clone();
        salt_image(&mut extra, &mut rng);
        twin = Some(extra);
    }
    let level = 1 + (rng.next_u32() % 9);
    let split = 8_192 + (rng.next_u32() as usize % 40_000);
    let cover_z = zlib_bytes(&filter_rows(&cover), level)?;
    let frame_z = frames
        .iter()
        .map(|f| zlib_bytes(&filter_rows(f), level))
        .collect::<Result<Vec<_>, String>>()?;
    let twin_z = twin.as_ref().map(|f| zlib_bytes(&filter_rows(f), level)).transpose()?;
    let num_anim = frames.len() as u32 + u32::from(twin_z.is_some());
    let delay_num = delay_num.max(1).saturating_add((rng.next_u32() % 17) as u16);
    let delay_den = delay_den.max(1);
    let mut chunks = vec![
        PNG_SIG.to_vec(),
        png_chunk(b"IHDR", &{
            let mut ihdr = Vec::with_capacity(13);
            ihdr.extend_from_slice(&w.to_be_bytes());
            ihdr.extend_from_slice(&h.to_be_bytes());
            ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
            ihdr
        }),
    ];
    chunks.extend(static_png_prefix(&mut rng));
    chunks.push(png_chunk(b"acTL", &[num_anim.to_be_bytes(), 0u32.to_be_bytes()].concat()));
    chunks.extend(split_chunks(b"IDAT", &cover_z, false, 0, split).0);
    let mut seq = 0u32;
    for zdata in &frame_z {
        let mut fctl = Vec::with_capacity(26);
        fctl.extend_from_slice(&seq.to_be_bytes());
        fctl.extend_from_slice(&w.to_be_bytes());
        fctl.extend_from_slice(&h.to_be_bytes());
        fctl.extend_from_slice(&0u32.to_be_bytes());
        fctl.extend_from_slice(&0u32.to_be_bytes());
        fctl.extend_from_slice(&delay_num.to_be_bytes());
        fctl.extend_from_slice(&delay_den.to_be_bytes());
        fctl.extend_from_slice(&[0, 0]);
        seq += 1;
        chunks.push(png_chunk(b"fcTL", &fctl));
        let (fdats, next) = split_chunks(b"fdAT", zdata, true, seq, split);
        seq = next;
        chunks.extend(fdats);
    }
    if let Some(zdata) = twin_z.as_ref() {
        let mut fctl = Vec::with_capacity(26);
        fctl.extend_from_slice(&seq.to_be_bytes());
        fctl.extend_from_slice(&w.to_be_bytes());
        fctl.extend_from_slice(&h.to_be_bytes());
        fctl.extend_from_slice(&0u32.to_be_bytes());
        fctl.extend_from_slice(&0u32.to_be_bytes());
        let twin_delay = 18 + (rng.next_u32() % 40) as u16;
        fctl.extend_from_slice(&twin_delay.to_be_bytes());
        fctl.extend_from_slice(&100u16.to_be_bytes());
        fctl.extend_from_slice(&[0, 0]);
        seq += 1;
        chunks.push(png_chunk(b"fcTL", &fctl));
        chunks.extend(split_chunks(b"fdAT", zdata, true, seq, split).0);
    }
    chunks.push(random_text_chunk(&mut rng));
    chunks.push(png_chunk(b"IEND", &[]));
    Ok(chunks.concat())
}

fn unique_filename(dir: &Path, name: Option<&str>, ext: &str) -> String {
    let base = name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| sanitize_filename(s, ext))
        .unwrap_or_else(|| format!("{}{ext}", Uuid::new_v4()));
    if !dir.join(&base).exists() {
        return base;
    }
    let stem = base.trim_end_matches(ext);
    for n in 2..1000 {
        let cand = format!("{stem}_{n}{ext}");
        if !dir.join(&cand).exists() {
            return cand;
        }
    }
    format!("{}{ext}", Uuid::new_v4())
}

pub(crate) fn save_png_image(img: &RgbaImage, label: &str) -> Result<SavedImage, String> {
    save_bytes(&encode_png(img)?, ".png", Some(label))
}

fn save_bytes(bytes: &[u8], ext: &str, name: Option<&str>) -> Result<SavedImage, String> {
    save_bytes_to(&default_output_dir().join("apng"), bytes, ext, name)
}

fn save_bytes_to(dir: &Path, bytes: &[u8], ext: &str, name: Option<&str>) -> Result<SavedImage, String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = dir.join(unique_filename(dir, name, ext));
    fs::write(&path, bytes).map_err(|e| e.to_string())?;
    let mime = match ext {
        ".gif" => "image/gif",
        ".webp" => "image/webp",
        _ => "image/png",
    };
    Ok(SavedImage {
        path: path.to_string_lossy().into_owned(),
        data_url: format!(
            "data:{mime};base64,{}",
            base64::engine::general_purpose::STANDARD.encode(bytes)
        ),
    })
}

pub(crate) fn clean_png_bytes(path: &Path) -> Result<Vec<u8>, String> {
    let bytes = fs::read(path).map_err(|e| format!("读取图片失败：{e}"))?;
    let img = image::load_from_memory(&bytes).map_err(|e| format!("解析图片失败：{e}"))?;
    encode_png(&strip_metadata(img.to_rgba8()))
}

fn encode_png(img: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(img.as_raw(), img.width(), img.height(), image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    Ok(out)
}

fn encode_gif(frames: &[RgbaImage], delay_ms: u32) -> Result<Vec<u8>, String> {
    use image::codecs::gif::{GifEncoder, Repeat};
    use image::{Delay, Frame};
    if frames.len() < 2 {
        return Err("合成 GIF 至少需要 2 张图".into());
    }
    let mut out = Vec::new();
    {
        let mut enc = GifEncoder::new(&mut out);
        enc.set_repeat(Repeat::Infinite).map_err(|e| e.to_string())?;
        let delay = Delay::from_numer_denom_ms(delay_ms.max(20), 1);
        for frame in frames {
            enc.encode_frame(Frame::from_parts(frame.clone(), 0, 0, delay))
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(out)
}

fn push_webp_chunk(out: &mut Vec<u8>, tag: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(tag);
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    if payload.len() % 2 == 1 {
        out.push(0);
    }
}

fn vp8l_payload(still: &[u8]) -> Result<Vec<u8>, String> {
    if still.len() < 20 || &still[..4] != b"RIFF" || &still[8..12] != b"WEBP" {
        return Err("WebP 帧编码失败".into());
    }
    let mut pos = 12usize;
    while pos + 8 <= still.len() {
        let tag = &still[pos..pos + 4];
        let size = u32::from_le_bytes(still[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let data_at = pos + 8;
        if data_at + size > still.len() {
            break;
        }
        if tag == b"VP8L" {
            return Ok(still[data_at..data_at + size].to_vec());
        }
        pos = data_at + size + (size & 1);
    }
    Err("WebP 帧编码失败".into())
}

fn still_vp8l(img: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut still = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut still)
        .write_image(img.as_raw(), img.width(), img.height(), image::ExtendedColorType::Rgba8)
        .map_err(|e| format!("WebP 帧编码失败：{e}"))?;
    vp8l_payload(&still)
}

fn apply_quality(img: &mut RgbaImage, quality: u8) {
    let quality = quality.clamp(1, 100);
    if quality >= 100 {
        return;
    }
    let step = ((100 - u32::from(quality)) / 2).max(1).min(32);
    for px in img.pixels_mut() {
        for channel in 0..3 {
            px.0[channel] = ((u32::from(px.0[channel]) / step) * step).min(255) as u8;
        }
    }
}

fn encode_animated_webp(frames: &[(&RgbaImage, u32)]) -> Result<Vec<u8>, String> {
    let (width, height) = frames.first().map(|(img, _)| img.dimensions()).unwrap_or((0, 0));
    if width == 0 || height == 0 {
        return Err("没有可编码的帧".into());
    }
    let mut body = Vec::new();
    let mut vp8x = vec![0x02 | 0x10, 0, 0, 0];
    vp8x.extend_from_slice(&(width - 1).to_le_bytes()[..3]);
    vp8x.extend_from_slice(&(height - 1).to_le_bytes()[..3]);
    push_webp_chunk(&mut body, b"VP8X", &vp8x);
    push_webp_chunk(&mut body, b"ANIM", &[255, 255, 255, 255, 0, 0]);
    for (img, duration) in frames {
        if img.dimensions() != (width, height) {
            return Err("动画帧尺寸必须一致".into());
        }
        let bitstream = still_vp8l(img)?;
        let mut frame = Vec::new();
        frame.extend_from_slice(&0u32.to_le_bytes()[..3]);
        frame.extend_from_slice(&0u32.to_le_bytes()[..3]);
        frame.extend_from_slice(&(width - 1).to_le_bytes()[..3]);
        frame.extend_from_slice(&(height - 1).to_le_bytes()[..3]);
        let hold = (*duration).min(0x00FF_FFFF);
        frame.extend_from_slice(&hold.to_le_bytes()[..3]);
        frame.push(0b0000_0011);
        push_webp_chunk(&mut frame, b"VP8L", &bitstream);
        push_webp_chunk(&mut body, b"ANMF", &frame);
    }
    let mut file = Vec::new();
    file.extend_from_slice(b"RIFF");
    file.extend_from_slice(&(body.len() as u32 + 4).to_le_bytes());
    file.extend_from_slice(b"WEBP");
    file.extend_from_slice(&body);
    Ok(file)
}

fn encode_cover_webp(cover: &RgbaImage, real: &RgbaImage, hold_ms: u32, pad: [u8; 4], quality: u8) -> Result<Vec<u8>, String> {
    let mut real = limit_side(real.clone());
    let (width, height) = real.dimensions();
    if width == 0 || height == 0 {
        return Err("真图尺寸无效".into());
    }
    let mut cover = fit_contain(&limit_side(cover.clone()), width, height, pad);
    apply_quality(&mut cover, quality);
    apply_quality(&mut real, quality);
    encode_animated_webp(&[(&cover, 100), (&real, hold_ms.clamp(20, 600_000))])
}

#[tauri::command]
pub fn apng_cover_webp(
    cover: String,
    real: String,
    delay_ms: Option<u32>,
    quality: Option<u8>,
    pad_color: Option<String>,
    name: Option<String>,
    out_dir: Option<String>,
) -> Result<SavedImage, String> {
    let pad = parse_color(pad_color.as_deref().unwrap_or("#ffffff"));
    let bytes = encode_cover_webp(
        &decode_data_url(&cover)?,
        &decode_data_url(&real)?,
        delay_ms.unwrap_or(60_000),
        pad,
        quality.unwrap_or(100),
    )?;
    let fallback = default_output_dir().join("apng");
    let dir = match out_dir.as_deref().map(str::trim).filter(|dir| !dir.is_empty()) {
        Some(dir) => std::path::PathBuf::from(dir),
        None => fallback,
    };
    save_bytes_to(&dir, &bytes, ".webp", name.as_deref())
}

#[tauri::command]
pub fn apng_open_dir(dir: String) -> Result<(), String> {
    let path = Path::new(dir.trim());
    if !path.is_dir() {
        return Err("目录不存在".into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let native = path.to_string_lossy().replace('/', "\\");
        std::process::Command::new("explorer")
            .raw_arg(format!("\"{native}\""))
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
    Ok(())
}

fn align_frames(frames: &[RgbaImage], pad: [u8; 4], by_first: bool) -> Vec<RgbaImage> {
    let cleaned: Vec<_> = frames.iter().cloned().map(limit_side).collect();
    if cleaned.is_empty() {
        return cleaned;
    }
    let (tw, th) = if by_first {
        cleaned[0].dimensions()
    } else {
        (
            cleaned.iter().map(|f| f.width()).max().unwrap_or(1),
            cleaned.iter().map(|f| f.height()).max().unwrap_or(1),
        )
    };
    let m = tw.max(th);
    let (tw, th) = if m > MAX_SIDE {
        let scale = MAX_SIDE as f32 / m as f32;
        (
            (tw as f32 * scale).round().max(1.0) as u32,
            (th as f32 * scale).round().max(1.0) as u32,
        )
    } else {
        (tw, th)
    };
    cleaned.into_iter().map(|f| fit_contain(&f, tw, th, pad)).collect()
}

#[tauri::command]
pub fn apng_disguise(
    cover: String,
    reals: Vec<String>,
    delay_ms: Option<u32>,
    pad_color: Option<String>,
    name: Option<String>,
    serial: Option<String>,
) -> Result<SavedImage, String> {
    if reals.is_empty() {
        return Err("请先加入至少一张真图".into());
    }
    let pad = parse_color(pad_color.as_deref().unwrap_or("#ffffff"));
    let frames = align_frames(
        &reals.iter().map(|s| decode_data_url(s)).collect::<Result<Vec<_>, _>>()?,
        pad,
        false,
    );
    let real0 = frames[0].clone();
    let cover_src = knockout_edge(limit_side(decode_data_url(&cover)?));
    let cover = fit_contain(&cover_src, real0.width(), real0.height(), pad);
    let delay = delay_ms.unwrap_or(400).max(20);
    let code = serial.as_deref();
    let bytes = if frames.len() == 1 {
        write_apng(&cover, &frames, 10, 100, code)?
    } else {
        write_apng(&cover, &frames, delay as u16, 1000, code)?
    };
    save_bytes(&bytes, ".png", name.as_deref())
}

#[tauri::command]
pub fn apng_gif(
    frames: Vec<String>,
    delay_ms: Option<u32>,
    pad_color: Option<String>,
    fit_first: Option<bool>,
    serial: Option<String>,
) -> Result<SavedImage, String> {
    let pad = parse_color(pad_color.as_deref().unwrap_or("#ffffff"));
    let mut aligned = align_frames(
        &frames.iter().map(|s| decode_data_url(s)).collect::<Result<Vec<_>, _>>()?,
        pad,
        fit_first.unwrap_or(false),
    );
    if let Some(code) = serial.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        for frame in &mut aligned {
            stamp_serial(frame, code);
        }
    }
    save_bytes(&encode_gif(&aligned, delay_ms.unwrap_or(400))?, ".gif", None)
}

#[tauri::command]
pub fn apng_clean(image: String) -> Result<String, String> {
    let img = decode_data_url(&image)?;
    data_url_png(&img)
}

#[tauri::command]
pub fn apng_strip(image: String, name: Option<String>) -> Result<SavedImage, String> {
    let img = limit_side(decode_data_url(&image)?);
    let label = name
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("cleaned");
    save_bytes(&encode_png(&img)?, ".png", Some(label))
}

struct GrainRng(u64);

impl GrainRng {
    fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x >> 33) as u32
    }

    fn unit(&mut self) -> f32 {
        self.next_u32() as f32 / u32::MAX as f32
    }

    fn gauss(&mut self) -> f32 {
        self.unit() + self.unit() + self.unit() - 1.5
    }
}

fn add_grain(img: &mut RgbaImage, amount: u32, size: u32, color: bool) {
    let amp = amount.clamp(1, 80) as f32;
    let cell = size.clamp(1, 12);
    let (w, h) = img.dimensions();
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0xA5A5_5A5A);
    let mut rng = GrainRng(seed | 1);
    if cell <= 1 {
        for px in img.pixels_mut() {
            if px.0[3] < 16 {
                continue;
            }
            let n = if color {
                [rng.gauss(), rng.gauss(), rng.gauss()]
            } else {
                let g = rng.gauss();
                [g, g, g]
            };
            for c in 0..3 {
                px.0[c] = (px.0[c] as f32 + n[c] * amp).round().clamp(0.0, 255.0) as u8;
            }
        }
        return;
    }
    let cw = ((w + cell - 1) / cell) as usize;
    let ch = ((h + cell - 1) / cell) as usize;
    let mut field = vec![[0f32; 3]; cw * ch];
    for sample in &mut field {
        if color {
            *sample = [rng.gauss(), rng.gauss(), rng.gauss()];
        } else {
            let g = rng.gauss();
            *sample = [g, g, g];
        }
    }
    for y in 0..h {
        for x in 0..w {
            let px = img.get_pixel_mut(x, y);
            if px.0[3] < 16 {
                continue;
            }
            let sample = field[(y / cell) as usize * cw + (x / cell) as usize];
            for c in 0..3 {
                px.0[c] = (px.0[c] as f32 + sample[c] * amp).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

#[tauri::command]
pub fn apng_grain(
    image: String,
    amount: Option<u32>,
    size: Option<u32>,
    color: Option<bool>,
    name: Option<String>,
) -> Result<SavedImage, String> {
    let mut img = decode_data_url(&image)?;
    add_grain(&mut img, amount.unwrap_or(18), size.unwrap_or(1), color.unwrap_or(true));
    let label = name
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("grain");
    save_bytes(&encode_png(&img)?, ".png", Some(label))
}

#[tauri::command]
pub fn apng_mosaic(image: String, block: Option<u32>) -> Result<SavedImage, String> {
    let img = decode_data_url(&image)?;
    let (w, h) = img.dimensions();
    let block = block.unwrap_or(16).clamp(4, 64);
    let sw = (w / block).max(1);
    let sh = (h / block).max(1);
    let small = imageops::resize(&img, sw, sh, imageops::FilterType::Nearest);
    let out = imageops::resize(&small, w, h, imageops::FilterType::Nearest);
    save_bytes(&encode_png(&out)?, ".png", Some("mosaic"))
}

#[tauri::command]
pub fn apng_restore(image: String) -> Result<Vec<SavedImage>, String> {
    let raw = if let Some((_, b64)) = image.split_once("base64,") {
        base64::engine::general_purpose::STANDARD
            .decode(b64.trim())
            .map_err(|e| e.to_string())?
    } else {
        fs::read(image.trim()).or_else(|_| {
            base64::engine::general_purpose::STANDARD
                .decode(image.trim())
                .map_err(|e| e.to_string())
        })?
    };
    let frames = extract_hidden(&raw)?;
    if frames.is_empty() {
        return Err("没有从这张图里拆出隐藏帧".into());
    }
    if frames.len() == 1 {
        return Ok(vec![save_bytes(&encode_png(&frames[0])?, ".png", Some("restored"))?]);
    }
    Ok(vec![save_bytes(&encode_gif(&frames, 400)?, ".gif", Some("restored"))?])
}

fn clipboard_path(path: &Path) -> Option<String> {
    if !path.is_file() {
        return None;
    }
    let abs = fs::canonicalize(path).unwrap_or_else(|_| {
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            std::env::current_dir()
                .map(|cwd| cwd.join(path))
                .unwrap_or_else(|_| path.to_path_buf())
        }
    });
    let text = abs.to_string_lossy();
    let text = text
        .strip_prefix(r"\\?\UNC\")
        .map(|rest| format!(r"\\{rest}"))
        .unwrap_or_else(|| text.strip_prefix(r"\\?\").unwrap_or(&text).to_string());
    let text = text.replace('/', "\\");
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn hdrop_bytes(paths: &[String]) -> Vec<u8> {
    let mut wide: Vec<u16> = Vec::new();
    for path in paths {
        wide.extend(path.encode_utf16());
        wide.push(0);
    }
    wide.push(0);
    let mut buf = vec![0u8; 20 + wide.len() * 2];
    buf[0..4].copy_from_slice(&20u32.to_le_bytes());
    buf[16..20].copy_from_slice(&1i32.to_le_bytes());
    for (i, unit) in wide.into_iter().enumerate() {
        let at = 20 + i * 2;
        buf[at..at + 2].copy_from_slice(&unit.to_le_bytes());
    }
    buf
}

#[tauri::command]
pub fn copy_image_files(paths: Vec<String>) -> Result<(), String> {
    let existing: Vec<String> = paths
        .iter()
        .map(Path::new)
        .filter_map(clipboard_path)
        .collect();
    if existing.is_empty() {
        return Err("没有可复制的图片文件".into());
    }
    #[cfg(windows)]
    {
        return windows_copy_files(&existing);
    }
    #[cfg(not(windows))]
    {
        let _ = existing;
        Err("当前系统不支持复制图片文件".into())
    }
}

#[cfg(windows)]
fn windows_copy_files(paths: &[String]) -> Result<(), String> {
    let hdrop = hdrop_bytes(paths);
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("clipboard".into())
        .spawn(move || {
            let result = unsafe { windows_set_clipboard(&hdrop) };
            let _ = tx.send(result);
        })
        .map_err(|e| format!("复制文件失败：{e}"))?;
    rx.recv()
        .map_err(|_| "复制文件失败：剪贴板线程中断".to_string())?
}

#[cfg(windows)]
unsafe fn windows_set_clipboard(hdrop: &[u8]) -> Result<(), String> {
    use std::ffi::c_void;
    type Handle = *mut c_void;
    const CF_HDROP: u32 = 15;
    const GMEM_MOVEABLE: u32 = 0x0002;
    const GMEM_ZEROINIT: u32 = 0x0040;
    const DROPEFFECT_COPY: u32 = 1;
    #[link(name = "ole32")]
    extern "system" {
        fn OleInitialize(reserved: *mut c_void) -> i32;
        fn OleUninitialize();
    }
    #[link(name = "user32")]
    extern "system" {
        fn OpenClipboard(hwnd: *mut c_void) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(format: u32, mem: Handle) -> Handle;
        fn RegisterClipboardFormatW(name: *const u16) -> u32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> Handle;
        fn GlobalLock(mem: Handle) -> *mut c_void;
        fn GlobalUnlock(mem: Handle) -> i32;
        fn GlobalFree(mem: Handle) -> Handle;
    }
    fn alloc_moveable(bytes: &[u8]) -> Result<Handle, String> {
        unsafe {
            let mem = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, bytes.len());
            if mem.is_null() {
                return Err("申请剪贴板内存失败".into());
            }
            let lock = GlobalLock(mem);
            if lock.is_null() {
                GlobalFree(mem);
                return Err("锁定剪贴板内存失败".into());
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), lock as *mut u8, bytes.len());
            GlobalUnlock(mem);
            Ok(mem)
        }
    }

    let hr = OleInitialize(std::ptr::null_mut());
    if hr < 0 {
        return Err("初始化剪贴板失败".into());
    }
    let mut opened = false;
    for _ in 0..25 {
        if OpenClipboard(std::ptr::null_mut()) != 0 {
            opened = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    if !opened {
        OleUninitialize();
        return Err("无法打开剪贴板，请稍后再试".into());
    }
    EmptyClipboard();
    let drop_mem = match alloc_moveable(hdrop) {
        Ok(mem) => mem,
        Err(err) => {
            CloseClipboard();
            OleUninitialize();
            return Err(err);
        }
    };
    if SetClipboardData(CF_HDROP, drop_mem).is_null() {
        GlobalFree(drop_mem);
        CloseClipboard();
        OleUninitialize();
        return Err("写入文件到剪贴板失败".into());
    }
    let effect = DROPEFFECT_COPY.to_le_bytes();
    let effect_name: Vec<u16> = "Preferred DropEffect\0".encode_utf16().collect();
    let effect_fmt = RegisterClipboardFormatW(effect_name.as_ptr());
    if effect_fmt != 0 {
        if let Ok(mem) = alloc_moveable(&effect) {
            if SetClipboardData(effect_fmt, mem).is_null() {
                GlobalFree(mem);
            }
        }
    }
    CloseClipboard();
    OleUninitialize();
    Ok(())
}

fn extract_hidden(data: &[u8]) -> Result<Vec<RgbaImage>, String> {
    if data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        return extract_webp_reals(data);
    }
    if data.len() < 16 || &data[..8] != PNG_SIG {
        let img = image::load_from_memory(data).map_err(|e| e.to_string())?.to_rgba8();
        return Ok(vec![img]);
    }
    let mut pos = 8usize;
    let mut frames = Vec::new();
    while pos + 8 <= data.len() {
        let len = u32::from_be_bytes(data[pos..pos + 4].try_into().unwrap()) as usize;
        if pos + 12 + len > data.len() {
            break;
        }
        let kind = &data[pos + 4..pos + 8];
        let payload = &data[pos + 8..pos + 8 + len];
        if kind == b"fcTL" && payload.len() >= 12 {
            let w = u32::from_be_bytes(payload[4..8].try_into().unwrap());
            let h = u32::from_be_bytes(payload[8..12].try_into().unwrap());
            if w * h > 4 {
                if let Some(img) = take_next_fdat(data, pos + 12 + len, w, h) {
                    frames.push(img);
                }
            }
        }
        if kind == b"IEND" {
            break;
        }
        pos += 12 + len;
    }
    if frames.len() == 2 && mean_abs_diff(&frames[0], &frames[1]) <= 10 {
        frames.pop();
    }
    if frames.is_empty() {
        let img = image::load_from_memory(data).map_err(|e| e.to_string())?.to_rgba8();
        frames.push(img);
    }
    Ok(frames)
}

fn extract_webp_reals(data: &[u8]) -> Result<Vec<RgbaImage>, String> {
    use image::AnimationDecoder;
    use std::io::Cursor;
    let decoder = image::codecs::webp::WebPDecoder::new(Cursor::new(data)).map_err(|e| e.to_string())?;
    if !decoder.has_animation() {
        let img = image::load_from_memory(data).map_err(|e| e.to_string())?.to_rgba8();
        return Ok(vec![img]);
    }
    let frames = decoder
        .into_frames()
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let mut images: Vec<RgbaImage> = frames.into_iter().map(|frame| frame.into_buffer()).collect();
    if images.len() > 1 {
        images.remove(0);
    }
    if images.is_empty() {
        return Err("没有从这张 WebP 里拆出帧".into());
    }
    Ok(images)
}

fn mean_abs_diff(a: &RgbaImage, b: &RgbaImage) -> u32 {
    if a.dimensions() != b.dimensions() {
        return 255;
    }
    let mut sum = 0u64;
    let mut n = 0u64;
    for (p, q) in a.pixels().zip(b.pixels()) {
        for c in 0..3 {
            sum += (p.0[c] as i16 - q.0[c] as i16).unsigned_abs() as u64;
            n += 1;
        }
    }
    if n == 0 { 255 } else { (sum / n) as u32 }
}

fn take_next_fdat(data: &[u8], mut pos: usize, w: u32, h: u32) -> Option<RgbaImage> {
    let mut z = Vec::new();
    while pos + 8 <= data.len() {
        let len = u32::from_be_bytes(data[pos..pos + 4].try_into().unwrap()) as usize;
        if pos + 12 + len > data.len() {
            break;
        }
        let kind = &data[pos + 4..pos + 8];
        let payload = &data[pos + 8..pos + 8 + len];
        if kind == b"fdAT" && payload.len() > 4 {
            z.extend_from_slice(&payload[4..]);
            pos += 12 + len;
            continue;
        }
        if kind == b"IDAT" {
            z.extend_from_slice(payload);
            pos += 12 + len;
            continue;
        }
        if kind == b"fcTL" || kind == b"IEND" {
            break;
        }
        pos += 12 + len;
    }
    let raw = inflate(&z)?;
    decode_filtered(&raw, w, h)
}

fn inflate(data: &[u8]) -> Option<Vec<u8>> {
    use flate2::read::ZlibDecoder;
    use std::io::Read;
    let mut dec = ZlibDecoder::new(data);
    let mut out = Vec::new();
    dec.read_to_end(&mut out).ok()?;
    Some(out)
}

fn decode_filtered(raw: &[u8], w: u32, h: u32) -> Option<RgbaImage> {
    let row = w as usize * 4;
    if raw.len() < (row + 1) * h as usize {
        return None;
    }
    let mut img = RgbaImage::new(w, h);
    for y in 0..h as usize {
        let o = y * (row + 1);
        if raw[o] != 0 {
            return None;
        }
        for x in 0..w as usize {
            let i = o + 1 + x * 4;
            img.put_pixel(x as u32, y as u32, Rgba([raw[i], raw[i + 1], raw[i + 2], raw[i + 3]]));
        }
    }
    Some(img)
}

fn is_image_path(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|ext| ext.to_str()).unwrap_or("").to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp"
    )
}

fn collect_images(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    if out.len() >= 200 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            dirs.push(path);
        } else if is_image_path(&path) {
            files.push(path);
        }
    }
    files.sort_by(|a, b| natural_file_cmp(a, b));
    dirs.sort_by(|a, b| natural_file_cmp(a, b));
    for path in files {
        out.push(path);
        if out.len() >= 200 {
            return;
        }
    }
    for path in dirs {
        collect_images(&path, out);
        if out.len() >= 200 {
            return;
        }
    }
}

fn saved_from_path(path: &Path) -> Option<SavedImage> {
    let bytes = fs::read(path).ok()?;
    let ext = path.extension().and_then(|item| item.to_str()).unwrap_or("png").to_ascii_lowercase();
    let mime = match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        _ => "image/png",
    };
    Some(SavedImage {
        path: path.to_string_lossy().into_owned(),
        data_url: format!(
            "data:{mime};base64,{}",
            base64::engine::general_purpose::STANDARD.encode(bytes)
        ),
    })
}

#[tauri::command]
pub async fn pick_image_folder(app: tauri::AppHandle) -> Result<Vec<SavedImage>, String> {
    use tauri_plugin_dialog::DialogExt;
    let folder = app.dialog().file().blocking_pick_folder();
    let Some(folder) = folder else {
        return Ok(Vec::new());
    };
    let Some(root) = folder.into_path().ok() else {
        return Ok(Vec::new());
    };
    let mut files = Vec::new();
    collect_images(&root, &mut files);
    Ok(files.iter().filter_map(|path| saved_from_path(path)).collect())
}

#[tauri::command]
pub async fn pick_images(app: tauri::AppHandle) -> Result<Vec<SavedImage>, String> {
    use tauri_plugin_dialog::DialogExt;
    let files = app
        .dialog()
        .file()
        .add_filter("图片", &["png", "jpg", "jpeg", "webp", "gif", "bmp"])
        .blocking_pick_files();
    let Some(files) = files else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for file in files {
        let Ok(path) = file.into_path() else { continue };
        if let Ok(bytes) = fs::read(&path) {
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("png")
                .to_ascii_lowercase();
            let mime = match ext.as_str() {
                "jpg" | "jpeg" => "image/jpeg",
                "gif" => "image/gif",
                "webp" => "image/webp",
                "bmp" => "image/bmp",
                _ => "image/png",
            };
            out.push(SavedImage {
                path: path.to_string_lossy().into_owned(),
                data_url: format!(
                    "data:{mime};base64,{}",
                    base64::engine::general_purpose::STANDARD.encode(bytes)
                ),
            });
        }
    }
    out.sort_by(|a, b| natural_file_cmp(Path::new(&a.path), Path::new(&b.path)));
    Ok(out)
}

fn natural_file_cmp(a: &Path, b: &Path) -> std::cmp::Ordering {
    let an = a.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let bn = b.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    natural_str_cmp(&an, &bn).then_with(|| an.cmp(&bn))
}

fn natural_str_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let mut ia = a.chars().peekable();
    let mut ib = b.chars().peekable();
    loop {
        match (ia.peek().copied(), ib.peek().copied()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (Some(_), None) => return std::cmp::Ordering::Greater,
            (Some(ca), Some(cb)) if ca.is_ascii_digit() && cb.is_ascii_digit() => {
                let mut sa = String::new();
                let mut sb = String::new();
                while ia.peek().is_some_and(|ch| ch.is_ascii_digit()) {
                    sa.push(ia.next().unwrap());
                }
                while ib.peek().is_some_and(|ch| ch.is_ascii_digit()) {
                    sb.push(ib.next().unwrap());
                }
                let na = sa.trim_start_matches('0');
                let nb = sb.trim_start_matches('0');
                let na = if na.is_empty() { "0" } else { na };
                let nb = if nb.is_empty() { "0" } else { nb };
                let ord = na.len().cmp(&nb.len()).then_with(|| na.cmp(nb));
                if ord != std::cmp::Ordering::Equal {
                    return ord;
                }
            }
            (Some(ca), Some(cb)) => {
                ia.next();
                ib.next();
                let ord = ca.to_ascii_lowercase().cmp(&cb.to_ascii_lowercase());
                if ord != std::cmp::Ordering::Equal {
                    return ord;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{extract_hidden, hdrop_bytes, natural_str_cmp, stamp_serial, write_apng};
    use image::RgbaImage;
    use std::cmp::Ordering;

    #[test]
    fn hdrop_payload_is_wide_and_double_null() {
        let raw = hdrop_bytes(&["C:\\temp\\a.png".into()]);
        assert_eq!(&raw[0..4], &20u32.to_le_bytes());
        assert_eq!(&raw[16..20], &1i32.to_le_bytes());
        assert_eq!(raw[raw.len() - 2..], [0, 0]);
        let wide: Vec<u16> = raw[20..]
            .chunks(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let text = String::from_utf16_lossy(&wide);
        assert!(text.starts_with("C:\\temp\\a.png"));
    }

    #[test]
    fn image_names_sort_like_the_folder() {
        let mut names = vec!["13.png", "2.png", "10.png", "1.png", "03.png"];
        names.sort_by(|a, b| natural_str_cmp(a, b));
        assert_eq!(names, vec!["1.png", "2.png", "03.png", "10.png", "13.png"]);
        assert_eq!(natural_str_cmp("1.png", "10.png"), Ordering::Less);
    }

    #[test]
    fn serial_changes_the_disguised_file() {
        let cover = RgbaImage::from_pixel(64, 64, image::Rgba([20, 40, 80, 255]));
        let real = RgbaImage::from_pixel(64, 64, image::Rgba([200, 30, 40, 255]));
        let a = write_apng(&cover, &[real.clone()], 10, 100, Some("007")).unwrap();
        let b = write_apng(&cover, &[real.clone()], 10, 100, Some("908")).unwrap();
        let plain = write_apng(&cover, &[real], 10, 100, None).unwrap();
        assert_ne!(a, b);
        assert_ne!(a, plain);
        assert!(!a.windows(18).any(|w| w == b"ChatBarApngDisguise"));
        assert!(!a.windows(12).any(|w| w == b"Comment\0IDAT"));
        assert!(!has_one_pixel_frame(&a));
        let idat_at = chunk_type_at(&a, b"IDAT").unwrap();
        let actl_at = chunk_type_at(&a, b"acTL").unwrap();
        assert!(actl_at < idat_at);
        let hidden = extract_hidden(&a).unwrap();
        assert_eq!(hidden.len(), 1);
        let mut stamped = RgbaImage::from_pixel(64, 64, image::Rgba([200, 30, 40, 255]));
        let before = stamped.clone();
        stamp_serial(&mut stamped, "042");
        assert_ne!(stamped.as_raw(), before.as_raw());
    }

    fn chunk_type_at(data: &[u8], kind: &[u8; 4]) -> Option<usize> {
        let mut pos = 8usize;
        while pos + 8 <= data.len() {
            let len = u32::from_be_bytes(data[pos..pos + 4].try_into().unwrap()) as usize;
            if pos + 12 + len > data.len() {
                break;
            }
            if &data[pos + 4..pos + 8] == kind {
                return Some(pos + 4);
            }
            if &data[pos + 4..pos + 8] == b"IEND" {
                break;
            }
            pos += 12 + len;
        }
        None
    }

    fn has_one_pixel_frame(data: &[u8]) -> bool {
        let mut pos = 8usize;
        while pos + 8 <= data.len() {
            let len = u32::from_be_bytes(data[pos..pos + 4].try_into().unwrap()) as usize;
            if pos + 12 + len > data.len() {
                break;
            }
            let kind = &data[pos + 4..pos + 8];
            let payload = &data[pos + 8..pos + 8 + len];
            if kind == b"fcTL" && payload.len() >= 12 {
                let w = u32::from_be_bytes(payload[4..8].try_into().unwrap());
                let h = u32::from_be_bytes(payload[8..12].try_into().unwrap());
                if w <= 1 && h <= 1 {
                    return true;
                }
            }
            if kind == b"IEND" {
                break;
            }
            pos += 12 + len;
        }
        false
    }

    #[test]
    fn cover_webp_restore_returns_the_real_frame() {
        use super::{encode_cover_webp, limit_side, mean_abs_diff};
        use image::Rgba;
        let mut cover = RgbaImage::new(32, 24);
        for px in cover.pixels_mut() {
            *px = Rgba([10, 20, 30, 255]);
        }
        let mut real = RgbaImage::new(18, 40);
        for (index, px) in real.pixels_mut().enumerate() {
            *px = Rgba([((index * 2) % 250) as u8, 80, 160, 255]);
        }
        let bytes = encode_cover_webp(&cover, &real, 60_000, [255, 255, 255, 255], 100).unwrap();
        let restored = extract_hidden(&bytes).unwrap();
        let expected = limit_side(real);
        assert_eq!(restored.len(), 1);
        assert_eq!(restored[0].dimensions(), expected.dimensions());
        assert_eq!(mean_abs_diff(&restored[0], &expected), 0);
    }
}

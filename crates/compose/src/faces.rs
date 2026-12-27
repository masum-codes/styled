//! Emojis as pictures. Windows takes several milliseconds to draw one of them for the first time and
//! still a part of one after that, so it is done once, on a thread of its own.
use crate::gfx::d3d_device;
use windows::core::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows_numerics::Vector2;

const COLS: usize = 8;
/// So many are handed over at once.
const SHEET: usize = 64;

/// Each as `px` by `px` pixels of premultiplied BGRA, in the order they were asked for. `done` gets the first of
/// a sheet and the sheet, and says whether to go on.
pub fn draw(all: &[&str], px: u32, mut done: impl FnMut(usize, Vec<Vec<u8>>) -> bool) -> Result<()> {
    unsafe {
        let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let device = factory.CreateDevice(&d3d_device()?.cast::<IDXGIDevice>()?)?;
        let dc = device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
        let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_ISOLATED)?;
        let f = write.CreateTextFormat(w!("Segoe UI Emoji"), None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, px as f32 * 0.68, w!(""))?;
        f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
        f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        let (w, h) = (px * COLS as u32, px * (SHEET / COLS) as u32);
        let format = D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED };
        let mut props = D2D1_BITMAP_PROPERTIES1 { pixelFormat: format, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET, ..Default::default() };
        let size = D2D_SIZE_U { width: w, height: h };
        let target = dc.CreateBitmap(size, None, 0, &props)?;
        props.bitmapOptions = D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW;
        let read = dc.CreateBitmap(size, None, 0, &props)?;
        dc.SetTarget(&target);
        let ink = dc.CreateSolidColorBrush(&D2D1_COLOR_F { r: 0.5, g: 0.5, b: 0.5, a: 1.0 }, None)?;
        for (n, sheet) in all.chunks(SHEET).enumerate() {
            dc.BeginDraw();
            dc.Clear(None);
            for (i, t) in sheet.iter().enumerate() {
                let utf: Vec<u16> = t.encode_utf16().collect();
                let l = write.CreateTextLayout(&utf, &f, px as f32, px as f32)?;
                let at = Vector2 { X: ((i % COLS) as u32 * px) as f32, Y: ((i / COLS) as u32 * px) as f32 };
                dc.DrawTextLayout(at, &l, &ink, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT | D2D1_DRAW_TEXT_OPTIONS_CLIP);
            }
            dc.EndDraw(None, None)?;
            read.CopyFromBitmap(None, &target, None)?;
            let m = read.Map(D2D1_MAP_OPTIONS_READ)?;
            let line = px as usize * 4;
            let cut = (0..sheet.len()).map(|i| {
                let from = (i / COLS) * px as usize * m.pitch as usize + (i % COLS) * line;
                (0..px as usize).flat_map(|y| std::slice::from_raw_parts(m.bits.add(from + y * m.pitch as usize), line)).copied().collect()
            });
            let cut = cut.collect();
            read.Unmap()?;
            if !done(n * SHEET, cut) {
                break;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn emojis_become_pictures_in_colour() {
        let all: Vec<&str> = ["🔥", "❤️", "👍"].repeat(30);
        let mut got = 0;
        super::draw(&all, 40, |from, v| {
            assert_eq!(from, got);
            got += v.len();
            for p in v {
                assert_eq!(p.len(), 40 * 40 * 4);
                let px = p.as_chunks::<4>().0;
                assert!(px.iter().filter(|p| p[3] > 0 && p[2] > p[0].saturating_add(40)).count() > 100);
                // Nothing of it is cut off.
                assert!(px[..40].iter().all(|p| p[3] < 40) && px[40 * 39..].iter().all(|p| p[3] < 40));
            }
            true
        })
        .unwrap();
        assert_eq!(got, 90);
    }
}

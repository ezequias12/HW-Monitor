//! Draws figures with Direct2D, in software, on a bitmap with per-pixel alpha.
//! Only this file knows about Direct2D and DirectWrite.
use super::scene::{Align, Area, Figure, Font, Rgba};
use std::{ptr, slice};
use windows::{
    Win32::{
        Foundation::RECT,
        Graphics::{
            Direct2D::{
                Common::{
                    D2D_RECT_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
                },
                D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_DRAW_TEXT_OPTIONS_NONE,
                D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES,
                D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_ROUNDED_RECT,
                D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1DCRenderTarget,
                ID2D1Factory, ID2D1SolidColorBrush,
            },
            DirectWrite::{
                DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_ITALIC,
                DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_TEXT_ALIGNMENT_CENTER,
                DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS,
                DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory5,
                IDWriteFontCollection, IDWriteFontCollection1, IDWriteInMemoryFontFileLoader,
                IDWriteTextFormat,
            },
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::{
                BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection,
                DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush, HBITMAP, HDC, HGDIOBJ,
                SelectObject,
            },
        },
    },
    core::{BOOL, HSTRING, Interface, Result, w},
};
use windows_numerics::Vector2;

/// The typeface of the app. It is not installed in Windows.
const APP_FONT: &[u8] = include_bytes!("../../ui/fonts/geist-mono.ttf");

/// A bitmap that both Direct2D and `UpdateLayeredWindow` can use.
pub struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: *const u8,
    size: (i32, i32),
}

impl Canvas {
    fn new(size: (i32, i32)) -> Result<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size.0,
                // Negative: the first row is the top one.
                biHeight: -size.1,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = ptr::null_mut();
        // SAFETY: the header describes the bitmap and every handle is released
        // once, here on failure or in `drop`.
        unsafe {
            let dc = CreateCompatibleDC(None);
            let bitmap = match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)
            {
                Ok(bitmap) => bitmap,
                Err(e) => {
                    let _ = DeleteDC(dc);
                    return Err(e);
                }
            };
            Ok(Self {
                dc,
                bitmap,
                previous: SelectObject(dc, bitmap.into()),
                bits: bits.cast(),
                size,
            })
        }
    }

    pub fn dc(&self) -> *mut core::ffi::c_void {
        self.dc.0
    }

    /// Premultiplied BGRA rows, from the top.
    pub fn pixels(&self) -> &[u8] {
        // SAFETY: the section holds width * height * 4 bytes and lives as long
        // as `self`. Pending GDI work is flushed before reading.
        unsafe {
            let _ = GdiFlush();
            slice::from_raw_parts(self.bits, (self.size.0 * self.size.1 * 4) as usize)
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: handles created in `new`. The bitmap is deselected first.
        unsafe {
            SelectObject(self.dc, self.previous);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

pub struct Painter {
    write: IDWriteFactory5,
    loader: IDWriteInMemoryFontFileLoader,
    fonts: IDWriteFontCollection1,
    target: ID2D1DCRenderTarget,
    /// Reused between widgets of the same size.
    canvas: Option<Canvas>,
}

impl Painter {
    pub fn new() -> Result<Self> {
        // SAFETY: plain factory calls with valid arguments. `loader` copies the
        // font data because no owner object is given.
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let target = factory.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                // In software: loading the graphics driver costs far more
                // memory than these small bitmaps need.
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                ..Default::default()
            })?;
            // ClearType needs an opaque background.
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);

            let write: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let loader = write.CreateInMemoryFontFileLoader()?;
            write.RegisterFontFileLoader(&loader)?;
            let fonts = (|| {
                let file = loader.CreateInMemoryFontFileReference(
                    &write,
                    APP_FONT.as_ptr().cast(),
                    APP_FONT.len() as u32,
                    None,
                )?;
                let set = write.CreateFontSetBuilder()?;
                set.AddFontFile(&file)?;
                write.CreateFontCollectionFromFontSet(&set.CreateFontSet()?)
            })()
            .inspect_err(|_| {
                let _ = write.UnregisterFontFileLoader(&loader);
            })?;
            Ok(Self {
                write,
                loader,
                fonts,
                target,
                canvas: None,
            })
        }
    }

    /// `size` is in physical pixels, the figures in logical ones.
    pub fn draw(&mut self, size: (i32, i32), scale: f32, figures: &[Figure]) -> Result<&Canvas> {
        let size = (size.0.max(1), size.1.max(1));
        let canvas = match self.canvas.take().filter(|c| c.size == size) {
            Some(canvas) => canvas,
            None => Canvas::new(size)?,
        };
        let bounds = RECT {
            left: 0,
            top: 0,
            right: size.0,
            bottom: size.1,
        };
        // SAFETY: the DC is alive and every BeginDraw is paired with an EndDraw.
        unsafe {
            self.target.BindDC(canvas.dc, &bounds)?;
            self.target.SetDpi(96. * scale, 96. * scale);
            self.target.BeginDraw();
            self.target.Clear(None);
            let drawn = figures.iter().try_for_each(|f| self.figure(f));
            self.target.EndDraw(None, None).and(drawn)?;
        }
        Ok(self.canvas.insert(canvas))
    }

    unsafe fn figure(&self, figure: &Figure) -> Result<()> {
        // SAFETY: called between BeginDraw and EndDraw, with live resources.
        unsafe {
            match figure {
                Figure::Box {
                    area, radius, fill, ..
                } => {
                    let shape = D2D1_ROUNDED_RECT {
                        rect: rect(area),
                        radiusX: *radius,
                        radiusY: *radius,
                    };
                    self.target
                        .FillRoundedRectangle(&shape, &self.brush(fill.unwrap_or(Rgba([0; 4])))?);
                }
                Figure::Text {
                    area,
                    text,
                    font,
                    color,
                    align,
                } => self.text(area, text, font, *color, *align)?,
                Figure::Path { .. } | Figure::Image { .. } => {}
            }
        }
        Ok(())
    }

    unsafe fn brush(&self, color: Rgba) -> Result<ID2D1SolidColorBrush> {
        let [r, g, b, a] = color.0.map(|v| f32::from(v) / 255.);
        // SAFETY: the colour outlives the call.
        unsafe {
            self.target
                .CreateSolidColorBrush(&D2D1_COLOR_F { r, g, b, a }, None)
        }
    }

    unsafe fn text(
        &self,
        area: &Area,
        text: &str,
        font: &Font,
        color: Rgba,
        align: Align,
    ) -> Result<()> {
        let text: Vec<u16> = text.encode_utf16().collect();
        let free = area.w <= 0.;
        let height = if area.h > 0. { area.h } else { f32::MAX };
        // SAFETY: the buffers outlive the calls that read them.
        unsafe {
            let format = self.format(font)?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let mut x = area.x;
            let (width, options) = if free {
                (f32::MAX, D2D1_DRAW_TEXT_OPTIONS_NONE)
            } else {
                format.SetTextAlignment(match align {
                    Align::Start => DWRITE_TEXT_ALIGNMENT_LEADING,
                    Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                    Align::End => DWRITE_TEXT_ALIGNMENT_TRAILING,
                })?;
                let cut = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    ..Default::default()
                };
                format.SetTrimming(&cut, &self.write.CreateEllipsisTrimmingSign(&format)?)?;
                (area.w, D2D1_DRAW_TEXT_OPTIONS_CLIP)
            };
            let layout = self.write.CreateTextLayout(&text, &format, width, height)?;
            if free && align != Align::Start {
                let mut metrics = DWRITE_TEXT_METRICS::default();
                layout.GetMetrics(&mut metrics)?;
                x -= match align {
                    Align::Center => metrics.widthIncludingTrailingWhitespace / 2.,
                    _ => metrics.widthIncludingTrailingWhitespace,
                };
            }
            self.target.DrawTextLayout(
                Vector2 { X: x, Y: area.y },
                &layout,
                &self.brush(color)?,
                options,
            );
        }
        Ok(())
    }

    /// Looks for the family among the bundled fonts first, then in Windows.
    unsafe fn format(&self, font: &Font) -> Result<IDWriteTextFormat> {
        let family = HSTRING::from(&font.family);
        let (mut index, mut found) = (0, BOOL(0));
        let style = if font.italic {
            DWRITE_FONT_STYLE_ITALIC
        } else {
            DWRITE_FONT_STYLE_NORMAL
        };
        // SAFETY: the outputs are valid and the strings are NUL terminated.
        unsafe {
            self.fonts.FindFamilyName(&family, &mut index, &mut found)?;
            let bundled: Option<IDWriteFontCollection> =
                found.as_bool().then(|| self.fonts.cast()).transpose()?;
            self.write.CreateTextFormat(
                &family,
                bundled.as_ref(),
                DWRITE_FONT_WEIGHT(font.weight.into()),
                style,
                DWRITE_FONT_STRETCH_NORMAL,
                font.size,
                w!("es"),
            )
        }
    }
}

impl Drop for Painter {
    fn drop(&mut self) {
        // SAFETY: registered in `new`. The factory is shared by the process, so
        // it would otherwise keep the loader.
        unsafe {
            let _ = self.write.UnregisterFontFileLoader(&self.loader);
        }
    }
}

fn rect(area: &Area) -> D2D_RECT_F {
    D2D_RECT_F {
        left: area.x,
        top: area.y,
        right: area.x + area.w,
        bottom: area.y + area.h,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(canvas: &Canvas, x: i32, y: i32) -> [u8; 4] {
        let at = ((y * canvas.size.0 + x) * 4) as usize;
        canvas.pixels()[at..at + 4].try_into().unwrap()
    }

    fn square(x: f32, fill: [u8; 4]) -> Figure {
        Figure::Box {
            area: Area {
                x,
                y: 0.,
                w: 10.,
                h: 10.,
            },
            radius: 0.,
            fill: Some(Rgba(fill)),
            border: None,
            clip: None,
        }
    }

    #[test]
    fn boxes_are_premultiplied_scaled_and_leave_the_rest_transparent() {
        let mut painter = Painter::new().unwrap();
        let canvas = painter
            .draw((40, 20), 1.5, &[square(0., [255, 0, 0, 128])])
            .unwrap();
        // Blue, green, red, alpha.
        assert_eq!(pixel(canvas, 14, 14), [0, 0, 128, 128]);
        assert_eq!(pixel(canvas, 16, 5), [0, 0, 0, 0]);
        // Nothing of the previous drawing is left on a reused bitmap.
        let canvas = painter
            .draw((40, 20), 1., &[square(20., [0, 255, 0, 255])])
            .unwrap();
        assert_eq!(pixel(canvas, 5, 5), [0, 0, 0, 0]);
        assert_eq!(pixel(canvas, 25, 5), [0, 255, 0, 255]);
    }

    /// First and last columns with ink.
    fn ink(canvas: &Canvas) -> Option<(i32, i32)> {
        let columns = (0..canvas.size.0)
            .filter(|&x| (0..canvas.size.1).any(|y| pixel(canvas, x, y)[3] > 40))
            .collect::<Vec<_>>();
        Some((*columns.first()?, *columns.last()?))
    }

    #[test]
    fn text_is_anchored_at_its_position_and_cut_at_its_width() {
        let mut painter = Painter::new().unwrap();
        let mut draw = |x: f32, w: f32, align| {
            let figure = Figure::Text {
                area: Area { x, y: 0., w, h: 0. },
                text: "00000000".into(),
                font: Font {
                    family: "Geist Mono".into(),
                    size: 20.,
                    weight: 400,
                    italic: false,
                },
                color: Rgba([255; 4]),
                align,
            };
            ink(painter.draw((200, 30), 1., &[figure]).unwrap()).unwrap()
        };
        // Eight digits of a 20 px monospaced face are 96 px wide.
        let (a, b) = draw(0., 0., Align::Start);
        assert!(a <= 3 && (90..=96).contains(&b), "{a} {b}");
        let (a, b) = draw(200., 0., Align::End);
        assert!((104..=107).contains(&a) && b >= 194, "{a} {b}");
        let (a, b) = draw(100., 0., Align::Center);
        assert!(
            (52..=55).contains(&a) && (142..=148).contains(&b),
            "{a} {b}"
        );
        let (_, b) = draw(0., 60., Align::Start);
        assert!(b <= 60, "{b}");
    }
}

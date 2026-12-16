//! Draws figures with Direct2D, in software, on a bitmap with per-pixel alpha.
//! Only this file knows about Direct2D, DirectWrite and WIC.
//!
//! The simpler software targets of Direct2D split every drawing among several
//! threads. For something this small that takes up to three times the processor
//! time, so the device is created here with that turned off.
use super::{
    place::Rect,
    scene::{Align, Area, CRITICAL, Figure, Font, Rgba},
    skin::Fit,
};
use std::{
    collections::HashMap,
    fs,
    mem::ManuallyDrop,
    path::{Path, PathBuf},
    ptr, slice,
};
use windows::{
    Win32::{
        Foundation::{
            E_INVALIDARG, E_POINTER, GENERIC_READ, HMODULE, WINCODEC_ERR_IMAGESIZEOUTOFRANGE,
            WINCODEC_ERR_UNKNOWNIMAGEFORMAT,
        },
        Graphics::{
            Direct2D::{
                Common::{
                    D2D_POINT_2U, D2D_RECT_F, D2D_RECT_U, D2D_SIZE_U,
                    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
                    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN,
                    D2D1_PIXEL_FORMAT,
                },
                D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_CPU_READ,
                D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
                D2D1_CAP_STYLE_ROUND, D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS,
                D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_DRAW_TEXT_OPTIONS_NONE,
                D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_INTERPOLATION_MODE_LINEAR,
                D2D1_LINE_JOIN_ROUND, D2D1_MAP_OPTIONS_READ, D2D1_ROUNDED_RECT,
                D2D1_STROKE_STYLE_PROPERTIES1, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
                D2D1CreateFactory, ID2D1Bitmap1, ID2D1DeviceContext, ID2D1Factory1,
                ID2D1PathGeometry1, ID2D1SolidColorBrush, ID2D1StrokeStyle1,
            },
            Direct3D::D3D_DRIVER_TYPE_WARP,
            Direct3D11::{
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS,
                D3D11_CREATE_DEVICE_SINGLETHREADED, D3D11_SDK_VERSION, D3D11CreateDevice,
                ID3D11Device,
            },
            DirectWrite::{
                DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_ITALIC,
                DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_TEXT_ALIGNMENT_CENTER,
                DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS,
                DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory5,
                IDWriteFontCollection, IDWriteFontCollection1, IDWriteFontFile,
                IDWriteInMemoryFontFileLoader, IDWriteTextFormat, IDWriteTextLayout,
            },
            Dxgi::{Common::DXGI_FORMAT_B8G8R8A8_UNORM, IDXGIDevice},
            Gdi::{
                BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection,
                DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush, HBITMAP, HDC, HGDIOBJ,
                SelectObject,
            },
            Imaging::{
                CLSID_WICImagingFactory, GUID_ContainerFormatJpeg, GUID_ContainerFormatPng,
                GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory, WICBitmapCacheOnLoad,
                WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnLoad,
            },
        },
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        },
    },
    core::{BOOL, HSTRING, Interface, Result, w},
};
use windows_numerics::Vector2;

/// The typeface of the app. It is not installed in Windows.
const APP_FONT: &[u8] = include_bytes!("../../ui/fonts/geist-mono.ttf");

/// With 96 dpi the size is in pixels, whatever an image file says.
const BITMAP: D2D1_BITMAP_PROPERTIES1 = D2D1_BITMAP_PROPERTIES1 {
    pixelFormat: D2D1_PIXEL_FORMAT {
        format: DXGI_FORMAT_B8G8R8A8_UNORM,
        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
    },
    dpiX: 96.,
    dpiY: 96.,
    bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
    colorContext: ManuallyDrop::new(None),
};
/// Longest side of an image, in pixels.
const MAX_IMAGE: u32 = 4096;
/// Side of the warning shown instead of a broken image without a size.
const BROKEN: f32 = 32.;

thread_local! {
    /// WIC needs COM in the thread. The window of the app may have already
    /// started it, with this mode or another one, and both are fine: the result
    /// is ignored, and it is never undone because others may depend on it.
    static COM: () = {
        // SAFETY: no pointers involved.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    };
}

/// A bitmap that both Direct2D and `UpdateLayeredWindow` can use.
pub struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: *mut u8,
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

    /// Copies a part from premultiplied BGRA rows that are `pitch` bytes apart.
    ///
    /// # Safety
    /// `rows` has to cover an area at least as large as the canvas, and the part
    /// has to be inside.
    unsafe fn fill(&mut self, rows: *const u8, pitch: usize, part: &Rect) {
        let stride = self.size.0 as usize * 4;
        let (left, width) = (part.left as usize * 4, part.width() as usize * 4);
        for y in part.top as usize..part.bottom as usize {
            // SAFETY: the section holds `stride` bytes for each row, and the
            // caller answers for the source and the part.
            unsafe {
                let source = rows.add(y * pitch + left);
                ptr::copy_nonoverlapping(source, self.bits.add(y * stride + left), width);
            }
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

/// Where one widget is drawn.
pub struct Surface {
    /// Direct2D draws here, and can only be read back through `copy`.
    target: ID2D1Bitmap1,
    copy: ID2D1Bitmap1,
    canvas: Canvas,
    /// What is drawn now, to repaint only the differences.
    items: Vec<Item>,
    scale: f32,
}

/// A figure with what takes long to work out.
struct Item {
    figure: Figure,
    /// Everything it paints falls inside.
    bounds: Area,
    text: Option<Laid>,
}

/// A text with its glyphs already placed.
struct Laid {
    layout: IDWriteTextLayout,
    origin: Vector2,
    options: D2D1_DRAW_TEXT_OPTIONS,
}

impl Surface {
    pub fn canvas(&self) -> &Canvas {
        &self.canvas
    }
}

/// What all the widgets share.
pub struct Painter {
    write: IDWriteFactory5,
    loader: IDWriteInMemoryFontFileLoader,
    fonts: IDWriteFontCollection1,
    factory: ID2D1Factory1,
    context: ID2D1DeviceContext,
    /// Round joins and ends.
    stroke: ID2D1StrokeStyle1,
    /// By path. The ones that cannot be read are kept as `None`, so that the
    /// disk is not read again on every drawing.
    images: HashMap<PathBuf, Option<ID2D1Bitmap1>>,
    /// Typefaces of the skins, by their list of files.
    collections: HashMap<Vec<PathBuf>, Option<IDWriteFontCollection1>>,
}

impl Painter {
    pub fn new() -> Result<Self> {
        COM.with(|()| ());
        // SAFETY: plain factory calls with valid arguments.
        unsafe {
            let factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let mut device: Option<ID3D11Device> = None;
            // WARP is the software driver: the one of the graphics card costs
            // far more memory than these small bitmaps need.
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_WARP,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT
                    | D3D11_CREATE_DEVICE_SINGLETHREADED
                    | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )?;
            let device: IDXGIDevice = device.ok_or(E_POINTER)?.cast()?;
            let context = factory
                .CreateDevice(&device)?
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            // ClearType needs an opaque background.
            context.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let stroke = factory.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES1 {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    miterLimit: 1.,
                    ..Default::default()
                },
                None,
            )?;
            let write: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let loader = write.CreateInMemoryFontFileLoader()?;
            write.RegisterFontFileLoader(&loader)?;
            let fonts = (|| {
                let file = memory_font(&write, &loader, APP_FONT)?;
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
                factory,
                context,
                stroke,
                images: HashMap::new(),
                collections: HashMap::new(),
            })
        }
    }

    /// An image that could not be read.
    pub fn broken(&self) -> Option<&Path> {
        let failed = self.images.iter().find(|(_, image)| image.is_none());
        failed.map(|(file, _)| file.as_path())
    }

    /// Drops images and typefaces, so that they are read from disk again.
    pub fn forget(&mut self) {
        self.images.clear();
        self.collections.clear();
    }

    /// `size` is in physical pixels.
    pub fn surface(&self, size: (i32, i32)) -> Result<Surface> {
        let size = (size.0.max(1), size.1.max(1));
        let pixels = D2D_SIZE_U {
            width: size.0 as u32,
            height: size.1 as u32,
        };
        let bitmap = |options| {
            let properties = D2D1_BITMAP_PROPERTIES1 {
                bitmapOptions: options,
                ..BITMAP
            };
            // SAFETY: the properties outlive the call and there is no source.
            unsafe { self.context.CreateBitmap(pixels, None, 0, &properties) }
        };
        Ok(Surface {
            target: bitmap(D2D1_BITMAP_OPTIONS_TARGET)?,
            copy: bitmap(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW)?,
            canvas: Canvas::new(size)?,
            items: Vec::new(),
            scale: 0.,
        })
    }

    /// The figures are in logical pixels. `fonts` are files of the skin: their
    /// families go before those of the app and Windows. Returns the part of the
    /// canvas that changed, in pixels, or `None` if nothing did.
    pub fn draw(
        &mut self,
        surface: &mut Surface,
        scale: f32,
        figures: &[Figure],
        fonts: &[PathBuf],
    ) -> Result<Option<Rect>> {
        for figure in figures {
            if let Figure::Image { file, .. } = figure
                && !self.images.contains_key(file)
            {
                let image = self.load(file).ok();
                self.images.insert(file.clone(), image);
            }
        }
        if !fonts.is_empty() && !self.collections.contains_key(fonts) {
            let collection = self.collect(fonts).ok();
            self.collections.insert(fonts.to_vec(), collection);
        }
        let skin = self.collections.get(fonts).and_then(Option::as_ref);
        let full = Rect::new((0, 0), surface.canvas.size);
        // Taken out, so that after an error the next drawing is complete.
        let mut old = std::mem::take(&mut surface.items);
        let complete = old.len() != figures.len() || surface.scale != scale;
        if complete {
            old.clear();
        }
        let mut dirty = Vec::new();
        let mut items = Vec::with_capacity(figures.len());
        let mut old = old.into_iter();
        for figure in figures {
            let item = match old.next() {
                Some(item) if item.figure == *figure => item,
                previous => {
                    let item = self.prepare(figure, skin)?;
                    for area in previous.iter().chain([&item]).map(|i| &i.bounds) {
                        add(&mut dirty, pixels(area, scale, &full));
                    }
                    item
                }
            };
            items.push(item);
        }
        if complete {
            dirty = vec![full];
        }
        dirty.retain(|r| r.width() > 0 && r.height() > 0);
        if !dirty.is_empty() {
            self.repaint(surface, scale, &items, &dirty)?;
        }
        surface.items = items;
        surface.scale = scale;
        Ok(dirty.into_iter().reduce(|a, b| union(&a, &b)))
    }

    /// Draws what touches these parts, and nothing outside of them.
    fn repaint(
        &self,
        surface: &mut Surface,
        scale: f32,
        items: &[Item],
        dirty: &[Rect],
    ) -> Result<()> {
        // SAFETY: every BeginDraw is paired with an EndDraw, every Push with a
        // Pop and every Map with an Unmap. The mapped rows are those of a bitmap
        // as big as the canvas, and so are the parts.
        unsafe {
            self.context.SetTarget(&surface.target);
            self.context.SetDpi(96. * scale, 96. * scale);
            self.context.BeginDraw();
            let drawn = dirty.iter().try_for_each(|part| {
                let clip = Area {
                    x: part.left as f32 / scale,
                    y: part.top as f32 / scale,
                    w: part.width() as f32 / scale,
                    h: part.height() as f32 / scale,
                };
                // It follows whole pixels, so it must not be softened.
                self.context
                    .PushAxisAlignedClip(&rect(&clip), D2D1_ANTIALIAS_MODE_ALIASED);
                self.context.Clear(None);
                let drawn = items
                    .iter()
                    .filter(|item| touch(&item.bounds, &clip))
                    .try_for_each(|item| self.item(item));
                self.context.PopAxisAlignedClip();
                drawn
            });
            let ended = self.context.EndDraw(None, None);
            self.context.SetTarget(None);
            ended.and(drawn)?;
            for part in dirty {
                let corner = D2D_POINT_2U {
                    x: part.left as u32,
                    y: part.top as u32,
                };
                let source = D2D_RECT_U {
                    left: part.left as u32,
                    top: part.top as u32,
                    right: part.right as u32,
                    bottom: part.bottom as u32,
                };
                surface
                    .copy
                    .CopyFromBitmap(Some(&corner), &surface.target, Some(&source))?;
            }
            let source = surface.copy.Map(D2D1_MAP_OPTIONS_READ)?;
            for part in dirty {
                surface
                    .canvas
                    .fill(source.bits, source.pitch as usize, part);
            }
            surface.copy.Unmap()
        }
    }

    fn prepare(&self, figure: &Figure, skin: Option<&IDWriteFontCollection1>) -> Result<Item> {
        let mut laid = None;
        let bounds = match figure {
            Figure::Box { area, clip, .. } => clip.unwrap_or(*area),
            Figure::Text {
                area,
                text,
                font,
                align,
                wrap,
                ..
            } => {
                let (line, bounds) = self.lay(area, text, font, *align, *wrap, skin)?;
                laid = Some(line);
                bounds
            }
            Figure::Path {
                lines, width, fill, ..
            } => {
                let base = fill.map(|(_, y)| [f32::NAN, y]);
                let points = lines.iter().flatten().copied().chain(base);
                // `min` and `max` skip the missing coordinate.
                let [l, t, r, b] = points.fold(
                    [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
                    |[l, t, r, b], [x, y]| [l.min(x), t.min(y), r.max(x), b.max(y)],
                );
                let half = width / 2.;
                Area {
                    x: l - half,
                    y: t - half,
                    w: r - l + width,
                    h: b - t + width,
                }
            }
            Figure::Image { area, file, .. } if area.w <= 0. || area.h <= 0. => {
                let image = self.images.get(file).and_then(Option::as_ref);
                // SAFETY: no pointers involved.
                let size = image.map(|image| unsafe { image.GetSize() });
                Area {
                    w: size.map_or(BROKEN, |s| s.width),
                    h: size.map_or(BROKEN, |s| s.height),
                    ..*area
                }
            }
            Figure::Image { area, .. } => *area,
        };
        Ok(Item {
            figure: figure.clone(),
            bounds,
            text: laid,
        })
    }

    /// The typefaces of these files, without the ones that cannot be read.
    fn collect(&self, files: &[PathBuf]) -> Result<IDWriteFontCollection1> {
        // SAFETY: plain factory calls with valid arguments.
        unsafe {
            let set = self.write.CreateFontSetBuilder()?;
            for file in files {
                let _ = fs::read(file)
                    .map_err(Into::into)
                    .and_then(|data| memory_font(&self.write, &self.loader, &data))
                    .and_then(|font| set.AddFontFile(&font));
            }
            self.write
                .CreateFontCollectionFromFontSet(&set.CreateFontSet()?)
        }
    }

    /// Looks for the family in the skin, then in the app and then in Windows.
    unsafe fn format(
        &self,
        font: &Font,
        skin: Option<&IDWriteFontCollection1>,
    ) -> Result<IDWriteTextFormat> {
        let family = HSTRING::from(&font.family);
        let style = if font.italic {
            DWRITE_FONT_STYLE_ITALIC
        } else {
            DWRITE_FONT_STYLE_NORMAL
        };
        // SAFETY: the outputs are valid and the strings are NUL terminated.
        unsafe {
            let mut bundled: Option<IDWriteFontCollection> = None;
            for fonts in skin.into_iter().chain([&self.fonts]) {
                let (mut index, mut found) = (0, BOOL(0));
                fonts.FindFamilyName(&family, &mut index, &mut found)?;
                if found.as_bool() {
                    bundled = Some(fonts.cast()?);
                    break;
                }
            }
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

    unsafe fn item(&self, item: &Item) -> Result<()> {
        // SAFETY: called between BeginDraw and EndDraw, with live resources.
        unsafe {
            match &item.figure {
                Figure::Box {
                    area,
                    radius,
                    fill,
                    border,
                    clip,
                } => {
                    if let Some(clip) = clip {
                        self.context
                            .PushAxisAlignedClip(&rect(clip), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                    }
                    let drawn = self.shape(area, *radius, *fill, *border);
                    // Before looking at the result: each Push needs its Pop.
                    if clip.is_some() {
                        self.context.PopAxisAlignedClip();
                    }
                    drawn
                }
                Figure::Text { color, .. } => {
                    if let Some(laid) = &item.text {
                        let brush = self.brush(*color)?;
                        self.context.DrawTextLayout(
                            laid.origin,
                            &laid.layout,
                            &brush,
                            laid.options,
                        );
                    }
                    Ok(())
                }
                Figure::Path {
                    lines,
                    color,
                    width,
                    fill,
                } => lines
                    .iter()
                    .try_for_each(|line| self.line(line, *color, *width, *fill)),
                Figure::Image {
                    area,
                    file,
                    opacity,
                    fit,
                } => self.image(area, file, *opacity, *fit),
            }
        }
    }

    unsafe fn shape(
        &self,
        area: &Area,
        radius: f32,
        fill: Option<Rgba>,
        border: Option<(Rgba, f32)>,
    ) -> Result<()> {
        let half = area.w.min(area.h) / 2.;
        let radius = radius.min(half).max(0.);
        let rounded = |inset: f32| D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: area.x + inset,
                top: area.y + inset,
                right: area.x + area.w - inset,
                bottom: area.y + area.h - inset,
            },
            radiusX: (radius - inset).max(0.),
            radiusY: (radius - inset).max(0.),
        };
        // SAFETY: called between BeginDraw and EndDraw, with live resources.
        unsafe {
            if let Some(color) = fill {
                self.context
                    .FillRoundedRectangle(&rounded(0.), &self.brush(color)?);
            }
            if let Some((color, width)) = border {
                // Half of the box already covers it whole.
                let width = width.min(half);
                if width > 0. {
                    let (shape, brush) = (rounded(width / 2.), self.brush(color)?);
                    // With a radius of 0 the other call still blurs the corners.
                    if shape.radiusX > 0. {
                        self.context
                            .DrawRoundedRectangle(&shape, &brush, width, None);
                    } else {
                        self.context.DrawRectangle(&shape.rect, &brush, width, None);
                    }
                }
            }
        }
        Ok(())
    }

    unsafe fn line(
        &self,
        line: &[[f32; 2]],
        color: Rgba,
        width: f32,
        fill: Option<(Rgba, f32)>,
    ) -> Result<()> {
        let (Some(first), Some(last)) = (line.first(), line.last()) else {
            return Ok(());
        };
        let mut points: Vec<_> = line.iter().map(|&[x, y]| Vector2 { X: x, Y: y }).collect();
        // SAFETY: called between BeginDraw and EndDraw, with live resources.
        unsafe {
            let stroke = if width > 0. && color.0[3] > 0 {
                Some(self.geometry(&points, false)?)
            } else {
                None
            };
            if let Some((color, base)) = fill {
                points.extend([last, first].map(|p| Vector2 { X: p[0], Y: base }));
                self.context.FillGeometry(
                    &self.geometry(&points, true)?,
                    &self.brush(color)?,
                    None,
                );
            }
            if let Some(stroke) = stroke {
                self.context
                    .DrawGeometry(&stroke, &self.brush(color)?, width, &self.stroke);
            }
        }
        Ok(())
    }

    /// A single figure through these points, filled only when it is closed.
    unsafe fn geometry(&self, points: &[Vector2], closed: bool) -> Result<ID2D1PathGeometry1> {
        let (begin, end) = if closed {
            (D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED)
        } else {
            (D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN)
        };
        let (first, rest) = points.split_first().ok_or(E_INVALIDARG)?;
        // SAFETY: the sink copies the points. The figure is ended and the sink
        // closed before the geometry is used.
        unsafe {
            let path = self.factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.BeginFigure(*first, begin);
            sink.AddLines(rest);
            sink.EndFigure(end);
            sink.Close()?;
            Ok(path)
        }
    }

    unsafe fn image(&self, area: &Area, file: &Path, opacity: f32, fit: Fit) -> Result<()> {
        let sized = area.w > 0. && area.h > 0.;
        // SAFETY: called between BeginDraw and EndDraw, with live resources. The
        // rectangles outlive the call that reads them.
        unsafe {
            let Some(image) = self.images.get(file).and_then(Option::as_ref) else {
                let side = |v| if sized { v } else { BROKEN };
                let area = Area {
                    w: side(area.w),
                    h: side(area.h),
                    ..*area
                };
                return self.shape(&area, 0., None, Some((CRITICAL, 1.)));
            };
            let size = image.GetSize();
            let (mut to, mut from) = (
                *area,
                Area {
                    x: 0.,
                    y: 0.,
                    w: size.width,
                    h: size.height,
                },
            );
            if !sized {
                (to.w, to.h) = (from.w, from.h);
            }
            let (x, y) = (to.w / from.w, to.h / from.h);
            match fit {
                Fit::Contain => to = centred(&to, from.w * x.min(y), from.h * x.min(y)),
                Fit::Cover => from = centred(&from, to.w / x.max(y), to.h / x.max(y)),
                Fit::Fill => {}
            }
            self.context.DrawBitmap(
                image,
                Some(&rect(&to)),
                opacity,
                D2D1_INTERPOLATION_MODE_LINEAR,
                Some(&rect(&from)),
                None,
            );
        }
        Ok(())
    }

    unsafe fn brush(&self, color: Rgba) -> Result<ID2D1SolidColorBrush> {
        let [r, g, b, a] = color.0.map(|v| f32::from(v) / 255.);
        // SAFETY: the colour outlives the call.
        unsafe {
            self.context
                .CreateSolidColorBrush(&D2D1_COLOR_F { r, g, b, a }, None)
        }
    }

    /// Places the glyphs of a text and works out where they fall.
    fn lay(
        &self,
        area: &Area,
        text: &str,
        font: &Font,
        align: Align,
        wrap: bool,
        skin: Option<&IDWriteFontCollection1>,
    ) -> Result<(Laid, Area)> {
        let text: Vec<u16> = text.encode_utf16().collect();
        let free = area.w <= 0.;
        let height = if area.h > 0. { area.h } else { f32::MAX };
        let mut metrics = DWRITE_TEXT_METRICS::default();
        // SAFETY: the buffers outlive the calls that read or write them.
        let layout = unsafe {
            let format = self.format(font, skin)?;
            if free || !wrap {
                format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            }
            if !free {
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
            }
            let width = if free { f32::MAX } else { area.w };
            let layout = self.write.CreateTextLayout(&text, &format, width, height)?;
            layout.GetMetrics(&mut metrics)?;
            layout
        };
        let width = metrics.widthIncludingTrailingWhitespace;
        let x = match align {
            Align::Center if free => area.x - width / 2.,
            Align::End if free => area.x - width,
            _ => area.x,
        };
        let laid = Laid {
            layout,
            origin: Vector2 { X: x, Y: area.y },
            options: if free {
                D2D1_DRAW_TEXT_OPTIONS_NONE
            } else {
                D2D1_DRAW_TEXT_OPTIONS_CLIP
            },
        };
        // Slanted or tall glyphs stick out of the line they are measured by.
        let spare = font.size / 2.;
        let bounds = Area {
            x: x - spare,
            y: area.y - spare,
            w: if free { width } else { area.w } + spare * 2.,
            h: if area.h > 0. { area.h } else { metrics.height } + spare * 2.,
        };
        Ok((laid, bounds))
    }

    /// Decodes an image completely, which leaves its file free.
    fn load(&self, file: &Path) -> Result<ID2D1Bitmap1> {
        // SAFETY: COM was started in `new`, and `Painter` cannot leave its
        // thread. Every argument outlives the call that reads it.
        unsafe {
            let wic: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let decoder = wic.CreateDecoderFromFilename(
                &HSTRING::from(file),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnLoad,
            )?;
            // The extension says nothing about the content, and Windows may have
            // codecs for many other formats.
            let format = decoder.GetContainerFormat()?;
            if format != GUID_ContainerFormatPng && format != GUID_ContainerFormatJpeg {
                return Err(WINCODEC_ERR_UNKNOWNIMAGEFORMAT.into());
            }
            let frame = decoder.GetFrame(0)?;
            let (mut w, mut h) = (0, 0);
            frame.GetSize(&mut w, &mut h)?;
            if w.max(h) > MAX_IMAGE {
                return Err(WINCODEC_ERR_IMAGESIZEOUTOFRANGE.into());
            }
            let converter = wic.CreateFormatConverter()?;
            converter.Initialize(
                &frame,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.,
                WICBitmapPaletteTypeCustom,
            )?;
            // Direct2D keeps its source alive, and that one would keep the file
            // open. A copy in memory depends on nothing.
            let pixels = wic.CreateBitmapFromSource(&converter, WICBitmapCacheOnLoad)?;
            self.context
                .CreateBitmapFromWicBitmap(&pixels, Some(&BITMAP))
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

fn memory_font(
    write: &IDWriteFactory5,
    loader: &IDWriteInMemoryFontFileLoader,
    data: &[u8],
) -> Result<IDWriteFontFile> {
    let size = u32::try_from(data.len()).map_err(|_| E_INVALIDARG)?;
    // SAFETY: `data` has that size, and the loader copies it because no owner
    // object is given.
    unsafe { loader.CreateInMemoryFontFileReference(write, data.as_ptr().cast(), size, None) }
}

/// The whole pixels that an area touches, and one more for soft edges.
fn pixels(area: &Area, scale: f32, full: &Rect) -> Rect {
    let low = |v: f32| (v * scale).floor() as i32 - 1;
    let high = |v: f32| ((v * scale).ceil() as i32).saturating_add(1);
    let left = low(area.x).clamp(0, full.right);
    let top = low(area.y).clamp(0, full.bottom);
    Rect {
        left,
        top,
        right: high(area.x + area.w).clamp(left, full.right),
        bottom: high(area.y + area.h).clamp(top, full.bottom),
    }
}

fn union(a: &Rect, b: &Rect) -> Rect {
    Rect {
        left: a.left.min(b.left),
        top: a.top.min(b.top),
        right: a.right.max(b.right),
        bottom: a.bottom.max(b.bottom),
    }
}

/// Adds a part, merged with those it overlaps: nothing is drawn twice.
fn add(parts: &mut Vec<Rect>, mut part: Rect) {
    /// Each part is a pass over all the figures.
    const MOST: usize = 8;
    while let Some(i) = parts.iter().position(|p| {
        parts.len() >= MOST
            || p.left < part.right
                && part.left < p.right
                && p.top < part.bottom
                && part.top < p.bottom
    }) {
        part = union(&parts.swap_remove(i), &part);
    }
    parts.push(part);
}

fn touch(a: &Area, b: &Area) -> bool {
    // The same spare pixel as in `pixels`, whatever the scale.
    const SPARE: f32 = 2.;
    a.x - SPARE < b.x + b.w
        && b.x < a.x + a.w + SPARE
        && a.y - SPARE < b.y + b.h
        && b.y < a.y + a.h + SPARE
}

/// An area of this size with the same centre.
fn centred(area: &Area, w: f32, h: f32) -> Area {
    Area {
        x: area.x + (area.w - w) / 2.,
        y: area.y + (area.h - h) / 2.,
        w,
        h,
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

    /// A painter with its surface, which is replaced when the size changes.
    struct Easel {
        painter: Painter,
        surface: Surface,
    }

    impl Easel {
        fn new() -> Self {
            let painter = Painter::new().unwrap();
            let surface = painter.surface((1, 1)).unwrap();
            Self { painter, surface }
        }

        fn draw(
            &mut self,
            size: (i32, i32),
            scale: f32,
            figures: &[Figure],
            fonts: &[PathBuf],
        ) -> Result<&Canvas> {
            if self.surface.canvas.size != size {
                self.surface = self.painter.surface(size)?;
            }
            self.painter
                .draw(&mut self.surface, scale, figures, fonts)?;
            Ok(self.surface.canvas())
        }

        fn forget(&mut self) {
            self.painter.forget();
            self.surface = self.painter.surface((1, 1)).unwrap();
        }
    }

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
        let mut painter = Easel::new();
        let canvas = painter
            .draw((40, 20), 1.5, &[square(0., [255, 0, 0, 128])], &[])
            .unwrap();
        // Blue, green, red, alpha.
        assert_eq!(pixel(canvas, 14, 14), [0, 0, 128, 128]);
        assert_eq!(pixel(canvas, 16, 5), [0, 0, 0, 0]);
        // Nothing of the previous drawing is left on a reused bitmap.
        let canvas = painter
            .draw((40, 20), 1., &[square(20., [0, 255, 0, 255])], &[])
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
        let mut painter = Easel::new();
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
                wrap: false,
            };
            ink(painter.draw((200, 30), 1., &[figure], &[]).unwrap()).unwrap()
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

    const RED: [u8; 4] = [0, 0, 255, 255];
    const BLUE: [u8; 4] = [255, 0, 0, 255];
    const NONE: [u8; 4] = [0; 4];

    fn area(x: f32, y: f32, w: f32, h: f32) -> Area {
        Area { x, y, w, h }
    }

    #[test]
    fn borders_stay_inside_their_box() {
        let mut painter = Easel::new();
        let mut draw = |radius| {
            let figure = Figure::Box {
                area: area(5., 5., 20., 20.),
                radius,
                fill: None,
                border: Some((Rgba([255, 0, 0, 255]), 2.)),
                clip: None,
            };
            let canvas = painter.draw((30, 30), 1., &[figure], &[]).unwrap();
            [
                (5, 15),
                (6, 15),
                (7, 15),
                (15, 15),
                (4, 15),
                (25, 15),
                (5, 5),
            ]
            .map(|(x, y)| pixel(canvas, x, y))
        };
        assert_eq!(draw(0.), [RED, RED, NONE, NONE, NONE, NONE, RED]);
        // A radius that does not fit gives a circle.
        let round = draw(100.);
        assert_eq!(round[3..], [NONE; 4]);
        assert!(round[0][3] > 200, "{round:?}");
    }

    #[test]
    fn clips_cut_their_box_and_nothing_else() {
        let clipped = Figure::Box {
            area: area(0., 0., 20., 10.),
            radius: 0.,
            fill: Some(Rgba([255, 0, 0, 255])),
            border: None,
            clip: Some(area(0., 0., 10., 10.)),
        };
        let mut painter = Easel::new();
        let figures = [clipped, square(20., [0, 0, 255, 255])];
        let canvas = painter.draw((30, 10), 1., &figures, &[]).unwrap();
        assert_eq!(pixel(canvas, 9, 5), RED);
        assert_eq!(pixel(canvas, 10, 5), NONE);
        assert_eq!(pixel(canvas, 25, 5), BLUE);
        assert_eq!(pixel(canvas, 29, 0), BLUE);
    }

    #[test]
    fn paths_are_stroked_over_their_fill() {
        let mut painter = Easel::new();
        let mut draw = |alpha, width, fill| {
            let figure = Figure::Path {
                lines: vec![vec![[5., 10.5], [20., 10.5], [35., 10.5]]],
                color: Rgba([255, 0, 0, alpha]),
                width,
                fill,
            };
            let canvas = painter.draw((40, 30), 1., &[figure], &[]).unwrap();
            [(20, 10), (20, 11), (20, 15), (20, 25), (20, 5)].map(|(x, y)| pixel(canvas, x, y))
        };
        let fill = Some((Rgba([0, 0, 255, 255]), 20.));
        assert_eq!(draw(255, 3., None), [RED, RED, NONE, NONE, NONE]);
        assert_eq!(draw(255, 3., fill), [RED, RED, BLUE, NONE, NONE]);
        for (alpha, width) in [(0, 3.), (255, 0.)] {
            assert_eq!(draw(alpha, width, None), [NONE; 5]);
            assert_eq!(draw(alpha, width, fill)[1..], [BLUE, BLUE, NONE, NONE]);
        }
    }

    /// Four by two pixels: the left half is red and the right one is blue.
    fn flag(file: &Path) {
        image::RgbaImage::from_fn(4, 2, |x, _| {
            image::Rgba(if x < 2 {
                [255, 0, 0, 255]
            } else {
                [0, 0, 255, 255]
            })
        })
        .save(file)
        .unwrap();
    }

    fn picture(file: &Path, side: f32, fit: Fit) -> Figure {
        Figure::Image {
            area: area(0., 0., side, side),
            file: file.into(),
            opacity: 1.,
            fit,
        }
    }

    #[test]
    fn images_fit_their_area() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.png");
        flag(&file);
        let mut painter = Easel::new();
        let mut draw = |side, fit, points: [(i32, i32); 5]| {
            let figures = [picture(&file, side, fit)];
            let canvas = painter.draw((50, 50), 1., &figures, &[]).unwrap();
            points.map(|(x, y)| pixel(canvas, x, y))
        };
        let points = [(0, 0), (39, 39), (2, 20), (37, 20), (40, 20)];
        assert_eq!(draw(40., Fit::Fill, points), [RED, BLUE, RED, BLUE, NONE]);
        assert_eq!(
            draw(40., Fit::Contain, points),
            [NONE, NONE, RED, BLUE, NONE]
        );
        let points = [(20, 9), (2, 11), (2, 28), (20, 30), (37, 28)];
        assert_eq!(
            draw(40., Fit::Contain, points),
            [NONE, RED, RED, NONE, BLUE]
        );
        // Twice as large as in `Contain`, the change of colour is twice as wide.
        let points = [(0, 0), (9, 20), (30, 20), (39, 39), (40, 20)];
        assert_eq!(draw(40., Fit::Cover, points), [RED, RED, BLUE, BLUE, NONE]);
        let points = [(0, 0), (1, 1), (2, 0), (3, 1), (4, 0)];
        assert_eq!(draw(0., Fit::Contain, points), [RED, RED, BLUE, BLUE, NONE]);
        let points = [(0, 1), (1, 0), (2, 1), (3, 0), (0, 2)];
        assert_eq!(draw(0., Fit::Cover, points), [RED, RED, BLUE, BLUE, NONE]);
    }

    /// Premultiplied BGRA of the warning.
    const WARNING: [u8; 4] = [105, 99, 255, 255];

    #[test]
    fn unreadable_images_show_a_red_border() {
        let dir = tempfile::tempdir().unwrap();
        let [missing, garbage, gif, wide] =
            ["a.png", "b.png", "c.png", "d.png"].map(|name| dir.path().join(name));
        fs::write(&garbage, "x").unwrap();
        // A complete image of one pixel, in a format that is not allowed.
        fs::write(
            &gif,
            b"GIF89a\x01\0\x01\0\x80\0\0\0\0\0\xff\xff\xff,\0\0\0\0\x01\0\x01\0\0\x02\x02D\x01\0;",
        )
        .unwrap();
        image::RgbaImage::new(MAX_IMAGE + 1, 1).save(&wide).unwrap();
        let mut painter = Easel::new();
        for file in [&missing, &garbage, &gif, &wide] {
            for (side, last) in [(20., 19), (0., 31)] {
                let figures = [picture(file, side, Fit::Contain)];
                let canvas = painter.draw((40, 40), 1., &figures, &[]).unwrap();
                let seen = [(0, 5), (5, last), (last, 5), (5, 5), (last + 1, 5)]
                    .map(|(x, y)| pixel(canvas, x, y));
                assert_eq!(seen, [WARNING, WARNING, WARNING, NONE, NONE], "{file:?}");
            }
        }
    }

    #[test]
    fn images_leave_their_file_free_and_are_kept_until_forgotten() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.png");
        let figures = [picture(&file, 20., Fit::Fill)];
        let mut painter = Easel::new();
        let mut corner = |forget| {
            if forget {
                painter.forget();
            }
            pixel(painter.draw((20, 20), 1., &figures, &[]).unwrap(), 0, 0)
        };
        // Failures are remembered as well.
        assert_eq!(corner(false), WARNING);
        flag(&file);
        assert_eq!(corner(false), WARNING);
        assert_eq!(corner(true), RED);
        fs::write(&file, "x").unwrap();
        assert_eq!(corner(false), RED);
        fs::remove_file(&file).unwrap();
        assert_eq!(corner(false), RED);
        assert_eq!(corner(true), WARNING);
    }

    #[test]
    fn skin_fonts_are_used_even_next_to_a_broken_one() {
        let dir = tempfile::tempdir().unwrap();
        let [broken, good, missing] = ["a.ttf", "b.ttf", "c.ttf"].map(|name| dir.path().join(name));
        fs::write(&broken, "garbage").unwrap();
        fs::copy("ui/fonts/geist-mono.ttf", &good).unwrap();
        let fonts = [broken, good.clone(), missing];
        let figure = Figure::Text {
            area: area(0., 0., 0., 0.),
            text: "00000000".into(),
            font: Font {
                family: "Geist Mono".into(),
                size: 20.,
                weight: 400,
                italic: false,
            },
            color: Rgba([255; 4]),
            align: Align::Start,
            wrap: false,
        };
        let mut painter = Easel::new();
        let canvas = painter
            .draw((200, 30), 1., slice::from_ref(&figure), &fonts)
            .unwrap();
        let (a, b) = ink(canvas).unwrap();
        assert!(a <= 3 && (90..=96).contains(&b), "{a} {b}");
        // The app has the same typeface, so the text alone proves nothing.
        let skin = painter.painter.collections[&fonts[..]].as_ref().unwrap();
        // SAFETY: plain getters of live objects.
        unsafe {
            assert_eq!(skin.GetFontFamilyCount(), 1);
            let Figure::Text { font, .. } = &figure else {
                unreachable!()
            };
            let used = painter.painter.format(font, Some(skin)).unwrap();
            let used = used.GetFontCollection().unwrap();
            assert_eq!(used, skin.cast().unwrap());
        }
        fs::remove_file(&good).unwrap();
    }

    /// Repainting the differences has to give the same as painting everything.
    #[test]
    fn partial_repaints_match_complete_ones() {
        let text = |x: f32, text: &str, size: f32, align| Figure::Text {
            area: Area {
                x,
                y: 8.,
                w: 0.,
                h: 0.,
            },
            text: text.into(),
            font: Font {
                family: "Geist Mono".into(),
                size,
                weight: 400,
                italic: true,
            },
            color: Rgba([255, 255, 255, 200]),
            align,
            wrap: false,
        };
        let scene = |n: usize| {
            let wave = |i: usize| [20. + i as f32 * 9., 60. + ((i * 7 + n * 5) % 23) as f32];
            vec![
                Figure::Box {
                    area: Area {
                        x: 0.5,
                        y: 0.5,
                        w: 150.,
                        h: 96.,
                    },
                    radius: 9.,
                    fill: Some(Rgba([10, 20, 30, 150])),
                    border: Some((Rgba([90, 90, 90, 255]), 1.)),
                    clip: None,
                },
                text(12., ["1", "88", "j%Q", "0"][n % 4], 31.3, Align::Start),
                text(140., ["7", "7", "fjf", "fj"][n % 4], 12., Align::End),
                square((n * 37 % 130) as f32 + 0.3, [200, 30, 90, 120]),
                Figure::Path {
                    lines: vec![(0..12).map(wave).collect()],
                    color: Rgba([0, 255, 128, 255]),
                    width: 1.7,
                    fill: Some((Rgba([0, 255, 128, 60]), 90.)),
                },
                square(if n < 6 { 3. } else { 200. }, [1, 2, 3, 255]),
            ]
        };
        let mut painter = Painter::new().unwrap();
        for scale in [1., 1.25, 1.5] {
            let size = (200, 150);
            let mut kept = painter.surface(size).unwrap();
            for n in 0..12 {
                let dirty = painter.draw(&mut kept, scale, &scene(n), &[]).unwrap();
                assert!(dirty.is_some());
                let mut fresh = painter.surface(size).unwrap();
                painter.draw(&mut fresh, scale, &scene(n), &[]).unwrap();
                let pairs = kept
                    .canvas
                    .pixels()
                    .iter()
                    .zip(fresh.canvas.pixels())
                    .enumerate();
                let worst = pairs.max_by_key(|(_, (a, b))| a.abs_diff(**b)).unwrap();
                assert!(
                    worst.1.0.abs_diff(*worst.1.1) <= 1,
                    "scale {scale}, step {n}: {worst:?}"
                );
            }
            let again = painter.draw(&mut kept, scale, &scene(11), &[]).unwrap();
            assert!(again.is_none());
        }
    }
}

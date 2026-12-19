//! Draws figures with Direct2D, in software, on a bitmap with per-pixel alpha.
//! Only this file knows about Direct2D, DirectWrite and WIC.
//!
//! The simpler software targets of Direct2D split every drawing among several
//! threads. For something this small that takes up to three times the processor
//! time, so the device is created here with that turned off.
use super::{
    outline::{Outline, Segment},
    place::Rect,
    scene::{Align, Area, Behind, CRITICAL, Figure, Font, Gradient, Look, MAX_STOPS, Paint, Rgba},
    skin::Fit,
    wallpaper::{self, Placement, Source, Wall},
};
use std::{
    collections::{HashMap, VecDeque},
    fs,
    mem::ManuallyDrop,
    path::{Path, PathBuf},
    ptr, slice,
    sync::Arc,
};
use windows::{
    Win32::{
        Foundation::{
            E_INVALIDARG, E_POINTER, GENERIC_READ, HMODULE, WINCODEC_ERR_IMAGESIZEOUTOFRANGE,
            WINCODEC_ERR_UNKNOWNIMAGEFORMAT,
        },
        Graphics::{
            Direct2D::{
                CLSID_D2D1ColorMatrix, CLSID_D2D1DisplacementMap, CLSID_D2D1GaussianBlur,
                CLSID_D2D1Morphology, CLSID_D2D1Shadow,
                Common::{
                    D2D_POINT_2U, D2D_RECT_F, D2D_RECT_U, D2D_SIZE_F, D2D_SIZE_U,
                    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_BORDER_MODE_HARD,
                    D2D1_COLOR_F, D2D1_COMPOSITE_MODE_SOURCE_OVER, D2D1_FIGURE_BEGIN_FILLED,
                    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN,
                    D2D1_FILL_MODE_WINDING, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT,
                },
                D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ARC_SEGMENT,
                D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL, D2D1_BITMAP_BRUSH_PROPERTIES1,
                D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_CPU_READ,
                D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
                D2D1_BRUSH_PROPERTIES, D2D1_BUFFER_PRECISION_8BPC_UNORM, D2D1_CAP_STYLE_FLAT,
                D2D1_CAP_STYLE_ROUND, D2D1_CHANNEL_SELECTOR_G, D2D1_CHANNEL_SELECTOR_R,
                D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED, D2D1_COLOR_SPACE_SRGB,
                D2D1_COLORMATRIX_PROP_CLAMP_OUTPUT, D2D1_COLORMATRIX_PROP_COLOR_MATRIX,
                D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_DISPLACEMENTMAP_PROP_SCALE,
                D2D1_DISPLACEMENTMAP_PROP_X_CHANNEL_SELECT,
                D2D1_DISPLACEMENTMAP_PROP_Y_CHANNEL_SELECT, D2D1_DRAW_TEXT_OPTIONS,
                D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE,
                D2D1_EXTEND_MODE_CLAMP, D2D1_EXTEND_MODE_WRAP, D2D1_FACTORY_TYPE_SINGLE_THREADED,
                D2D1_GAUSSIANBLUR_PROP_BORDER_MODE, D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION,
                D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, D2D1_INTERPOLATION_MODE_LINEAR,
                D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1, D2D1_LINE_JOIN_ROUND,
                D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_MAP_OPTIONS_READ,
                D2D1_MORPHOLOGY_MODE_DILATE, D2D1_MORPHOLOGY_PROP_HEIGHT,
                D2D1_MORPHOLOGY_PROP_MODE, D2D1_MORPHOLOGY_PROP_WIDTH, D2D1_PROPERTY_TYPE_BOOL,
                D2D1_PROPERTY_TYPE_ENUM, D2D1_PROPERTY_TYPE_FLOAT, D2D1_PROPERTY_TYPE_MATRIX_5X4,
                D2D1_PROPERTY_TYPE_UINT32, D2D1_PROPERTY_TYPE_VECTOR4,
                D2D1_QUADRATIC_BEZIER_SEGMENT, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES,
                D2D1_ROUNDED_RECT, D2D1_SHADOW_PROP_BLUR_STANDARD_DEVIATION,
                D2D1_SHADOW_PROP_COLOR, D2D1_STROKE_STYLE_PROPERTIES1,
                D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
                D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1Bitmap1,
                ID2D1BitmapBrush1, ID2D1Brush, ID2D1DeviceContext, ID2D1Factory1, ID2D1Geometry,
                ID2D1Image, ID2D1PathGeometry1, ID2D1StrokeStyle1,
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
                GUID_WICPixelFormat32bppPBGRA, IWICBitmapDecoder, IWICBitmapSource,
                IWICImagingFactory, WICBitmapCacheOnLoad, WICBitmapDitherTypeNone,
                WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
                WICDecodeMetadataCacheOnLoad,
            },
        },
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        },
    },
    core::{BOOL, HSTRING, Interface, Result, w},
};
use windows_numerics::{Matrix3x2, Vector2};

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
/// Longest side of the image of a player once it is in memory.
const MAX_COVER: u32 = 512;
/// Longest side of a photo of a slideshow. Cameras give much more than a
/// widget shows.
const MAX_PHOTO: u32 = 1280;
/// Photos of slideshows kept in memory.
const PHOTOS: usize = 4;
/// Side of the warning shown instead of a broken image without a size.
const BROKEN: f32 = 32.;
/// Blurred backgrounds kept at once. Each one takes up to 1.3 MB.
const FROSTS: usize = 4;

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
    /// The figures of a `Figure::Styled`.
    children: Vec<Item>,
    /// The same figures already drawn with their effects, from back to front.
    layers: Vec<(ID2D1Image, Vector2)>,
    /// What a `Figure::Backdrop` is filled with. `None` if its background
    /// could not be made.
    backdrop: Option<ID2D1Brush>,
}

/// The background of a monitor, already blurred and saturated, ready for any
/// widget on it to take its part.
struct Frost {
    wall: Arc<Wall>,
    key: Key,
    /// `None` if it could not be made: then the backdrop is not drawn, and
    /// whatever is under it shows.
    bitmap: Option<ID2D1Bitmap1>,
}

/// The blur in physical pixels and the saturation, rounded.
type Key = (u32, u32);

fn key(blur: f32, saturation: f32) -> Key {
    (
        (blur * 10.).round() as u32,
        (saturation * 100.).round() as u32,
    )
}

/// A text with its glyphs already placed.
struct Laid {
    layout: IDWriteTextLayout,
    origin: Vector2,
    /// What a gradient spans.
    area: Area,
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
    /// Round joins and flat ends.
    flat: ID2D1StrokeStyle1,
    /// By path. The ones that cannot be read are kept as `None`, so that the
    /// disk is not read again on every drawing.
    images: HashMap<PathBuf, Option<ID2D1Bitmap1>>,
    /// The images that are photos of a slideshow, from the oldest.
    photos: VecDeque<PathBuf>,
    /// The last one of the player, by its number. `None` if it is not valid.
    cover: Option<(u64, Option<ID2D1Bitmap1>)>,
    /// Typefaces of the skins, by their list of files.
    collections: HashMap<Vec<PathBuf>, Option<IDWriteFontCollection1>>,
    /// From the least to the most recently used.
    frosts: Vec<Frost>,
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
            let stroke = |ends| {
                let properties = D2D1_STROKE_STYLE_PROPERTIES1 {
                    startCap: ends,
                    endCap: ends,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    miterLimit: 1.,
                    ..Default::default()
                };
                factory.CreateStrokeStyle(&properties, None)
            };
            let (stroke, flat) = (stroke(D2D1_CAP_STYLE_ROUND)?, stroke(D2D1_CAP_STYLE_FLAT)?);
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
                flat,
                images: HashMap::new(),
                photos: VecDeque::new(),
                cover: None,
                collections: HashMap::new(),
                frosts: Vec::new(),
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
        self.photos.clear();
        self.cover = None;
        self.collections.clear();
    }

    /// Drops the blurred backgrounds of every wall but these.
    pub fn keep(&mut self, walls: &[Arc<Wall>]) {
        self.frosts.retain(|frost| walls.contains(&frost.wall));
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
        self.load_all(figures, scale);
        self.forget_photos(figures);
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
                    let item = self.prepare(figure, skin, scale)?;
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

    /// Keeps only the newest photos of slideshows, except the ones that these
    /// figures show. Another widget that needs one reads it again.
    fn forget_photos(&mut self, figures: &[Figure]) {
        fn shows(figures: &[Figure], photo: &Path) -> bool {
            figures.iter().any(|figure| match figure {
                Figure::Image { file, .. } => file == photo,
                Figure::Styled { figures, .. } => shows(figures, photo),
                _ => false,
            })
        }
        while self.photos.len() > PHOTOS {
            let Some(at) = self.photos.iter().position(|p| !shows(figures, p)) else {
                break;
            };
            if let Some(old) = self.photos.remove(at) {
                self.images.remove(&old);
            }
        }
    }

    /// Reads the images that these figures need for the first time, and makes
    /// the backgrounds of their backdrops.
    fn load_all(&mut self, figures: &[Figure], scale: f32) {
        for figure in figures {
            match figure {
                Figure::Image { file, slide, .. } => {
                    if !self.images.contains_key(file) {
                        let image = self.load(file, slide.then_some(MAX_PHOTO)).ok();
                        self.images.insert(file.clone(), image);
                        if *slide {
                            self.photos.push_back(file.clone());
                        }
                    }
                }
                Figure::Needle { file, .. } => {
                    if !self.images.contains_key(file) {
                        let image = self.load(file, None).ok();
                        self.images.insert(file.clone(), image);
                    }
                }
                Figure::Cover { cover, .. } => {
                    if self.cover.as_ref().is_none_or(|(id, _)| *id != cover.id) {
                        self.cover = Some((cover.id, self.load_cover(&cover.data).ok()));
                    }
                }
                Figure::Backdrop {
                    frost,
                    saturation,
                    behind,
                    ..
                } => {
                    let (blur, saturation) = (frost * scale, *saturation);
                    let key = key(blur, saturation);
                    let found = self
                        .frosts
                        .iter()
                        .position(|f| f.key == key && f.wall == behind.wall);
                    let used = match found {
                        Some(index) => self.frosts.remove(index),
                        None => {
                            let bitmap = self.frost(&behind.wall, blur, saturation);
                            if let Err(e) = &bitmap {
                                eprintln!("HW Monitor: widgets: no se pudo preparar el fondo: {e}");
                            }
                            if self.frosts.len() >= FROSTS {
                                self.frosts.remove(0);
                            }
                            Frost {
                                wall: behind.wall.clone(),
                                key,
                                bitmap: bitmap.ok(),
                            }
                        }
                    };
                    self.frosts.push(used);
                }
                Figure::Styled { figures, .. } => self.load_all(figures, scale),
                _ => {}
            }
        }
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

    fn prepare(
        &self,
        figure: &Figure,
        skin: Option<&IDWriteFontCollection1>,
        scale: f32,
    ) -> Result<Item> {
        let mut laid = None;
        let mut children = Vec::new();
        let mut layers = Vec::new();
        let mut backdrop = None;
        let bounds = match figure {
            Figure::Box { area, clip, .. } => clip.unwrap_or(*area),
            Figure::Text {
                area,
                text,
                font,
                align,
                valign,
                wrap,
                ..
            } => {
                let (line, bounds) = self.lay(area, text, font, [*align, *valign], *wrap, skin)?;
                laid = Some(line);
                bounds
            }
            Figure::Path {
                lines, width, fill, ..
            } => {
                let base = fill.map(|(_, y)| [f32::NAN, y]);
                let points = lines.iter().flatten().copied().chain(base);
                grown(&around(points), width / 2.)
            }
            Figure::Arc { area, .. } => {
                let side = area.w.min(area.h);
                centred(area, side, side)
            }
            Figure::Columns { columns, .. } => around(
                columns
                    .iter()
                    .flat_map(|c| [[c.x, c.y], [c.x + c.w, c.y + c.h]]),
            ),
            Figure::Outline {
                at,
                outline,
                stroke,
                ..
            } => {
                let bounds = outline.bounds();
                let bounds = Area {
                    x: at[0] + bounds.x,
                    y: at[1] + bounds.y,
                    ..bounds
                };
                grown(&bounds, stroke.map_or(0., |(_, width)| width / 2.))
            }
            Figure::Needle {
                centre,
                file,
                pivot,
                zoom,
                angle,
            } => match self.images.get(file).and_then(Option::as_ref) {
                Some(image) => {
                    // SAFETY: no pointers involved.
                    let size = unsafe { image.GetSize() };
                    let (w, h) = (size.width, size.height);
                    let turn = turned(*centre, *pivot, *zoom, *angle, size);
                    let corners = [[0., 0.], [w, 0.], [0., h], [w, h]];
                    around(corners.into_iter().map(|[x, y]| {
                        [
                            x * turn.M11 + y * turn.M21 + turn.M31,
                            x * turn.M12 + y * turn.M22 + turn.M32,
                        ]
                    }))
                }
                None => broken(*centre),
            },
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
            Figure::Image { area, .. } | Figure::Cover { area, .. } => *area,
            Figure::Backdrop {
                area,
                radius,
                frost,
                saturation,
                refract,
                behind,
            } => {
                let flat = self.cut(behind, key(frost * scale, *saturation), scale)?;
                backdrop = match flat {
                    Some(flat) if *refract > 0. => {
                        Some(self.bend(&flat, area, *radius, *refract, scale)?)
                    }
                    flat => flat.map(|flat| flat.cast()).transpose()?,
                };
                *area
            }
            Figure::Styled { figures, look } => {
                for figure in figures {
                    children.push(self.prepare(figure, skin, scale)?);
                }
                layers = self.effects(&children, look)?;
                spread(&children, look)
            }
        };
        Ok(Item {
            figure: figure.clone(),
            bounds,
            text: laid,
            children,
            layers,
            backdrop,
        })
    }

    /// Draws the items apart, once, and derives from that everything else. Empty
    /// if there is nothing to derive.
    fn effects(&self, items: &[Item], look: &Look) -> Result<Vec<(ID2D1Image, Vector2)>> {
        if look.blur <= 0. && look.outline.is_none() && look.shadow.is_none() {
            return Ok(Vec::new());
        }
        let here = Vector2 { X: 0., Y: 0. };
        // SAFETY: `prepare` is called outside of any BeginDraw, and this one is
        // paired with its EndDraw. The properties have the type and the size
        // that each effect documents.
        unsafe {
            let list = self.context.CreateCommandList()?;
            self.context.SetTarget(&list);
            self.context.SetDpi(96., 96.);
            self.context.BeginDraw();
            let drawn = self.clipped(items, look);
            let ended = self.context.EndDraw(None, None);
            self.context.SetTarget(None);
            ended.and(drawn)?;
            list.Close()?;
            let drawing: ID2D1Image = list.cast()?;
            // One colour with the shape of what was drawn.
            let shade = |input: &ID2D1Image, color: Rgba, blur: f32| {
                let effect = self.context.CreateEffect(&CLSID_D2D1Shadow)?;
                effect.SetInput(0, input, true);
                let color = color.0.map(|v| f32::from(v) / 255.);
                let index = D2D1_SHADOW_PROP_COLOR.0 as u32;
                effect.SetValue(index, D2D1_PROPERTY_TYPE_VECTOR4, &floats(&color))?;
                let index = D2D1_SHADOW_PROP_BLUR_STANDARD_DEVIATION.0 as u32;
                effect.SetValue(index, D2D1_PROPERTY_TYPE_FLOAT, &(blur / 2.).to_ne_bytes())?;
                effect.GetOutput()
            };
            let mut layers = Vec::new();
            let mut outline = None;
            if let Some((color, width)) = look.outline {
                let effect = self.context.CreateEffect(&CLSID_D2D1Morphology)?;
                effect.SetInput(0, &drawing, true);
                let mode = D2D1_MORPHOLOGY_MODE_DILATE.0.to_ne_bytes();
                let index = D2D1_MORPHOLOGY_PROP_MODE.0 as u32;
                effect.SetValue(index, D2D1_PROPERTY_TYPE_ENUM, &mode)?;
                let side = ((width * 2.).round() as u32 + 1).to_ne_bytes();
                for index in [D2D1_MORPHOLOGY_PROP_WIDTH, D2D1_MORPHOLOGY_PROP_HEIGHT] {
                    effect.SetValue(index.0 as u32, D2D1_PROPERTY_TYPE_UINT32, &side)?;
                }
                outline = Some(shade(&effect.GetOutput()?, color, 0.)?);
            }
            if let Some(shadow) = look.shadow {
                let [x, y] = shadow.offset;
                let shape = outline.as_ref().unwrap_or(&drawing);
                let image = shade(shape, shadow.color, shadow.blur)?;
                layers.push((image, Vector2 { X: x, Y: y }));
            }
            layers.extend(outline.map(|image| (image, here)));
            if look.blur > 0. {
                let effect = self.context.CreateEffect(&CLSID_D2D1GaussianBlur)?;
                effect.SetInput(0, &drawing, true);
                let index = D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32;
                let blur = (look.blur / 2.).to_ne_bytes();
                effect.SetValue(index, D2D1_PROPERTY_TYPE_FLOAT, &blur)?;
                layers.push((effect.GetOutput()?, here));
            } else {
                layers.push((drawing, here));
            }
            Ok(layers)
        }
    }

    /// The items, without what falls out of the clip.
    unsafe fn clipped(&self, items: &[Item], look: &Look) -> Result<()> {
        // SAFETY: called between BeginDraw and EndDraw, with live resources, and
        // the push is paired with its pop. The parameters are a plain structure
        // whose only reference is released after the call.
        unsafe {
            let mask = match look.clip {
                Some((area, radius)) => {
                    let radius = radius.min(area.w.min(area.h) / 2.);
                    let shape = D2D1_ROUNDED_RECT {
                        rect: rect(&area),
                        radiusX: radius,
                        radiusY: radius,
                    };
                    let shape = self.factory.CreateRoundedRectangleGeometry(&shape)?;
                    Some((area, shape.cast::<ID2D1Geometry>()?))
                }
                None => None,
            };
            if let Some((area, shape)) = &mask {
                let mut layer = D2D1_LAYER_PARAMETERS1 {
                    contentBounds: rect(area),
                    geometricMask: ManuallyDrop::new(Some(shape.clone())),
                    maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    maskTransform: Matrix3x2::identity(),
                    opacity: 1.,
                    opacityBrush: ManuallyDrop::new(None),
                    layerOptions: D2D1_LAYER_OPTIONS1_NONE,
                };
                self.context.PushLayer(&layer, None);
                ManuallyDrop::drop(&mut layer.geometricMask);
            }
            let drawn = items.iter().try_for_each(|item| self.item(item));
            if mask.is_some() {
                self.context.PopLayer();
            }
            drawn
        }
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
                        let brush = self.brush(color, &laid.area)?;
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
                    area,
                    lines,
                    color,
                    width,
                    round,
                    fill,
                } => {
                    let style = self.ends(*round);
                    lines
                        .iter()
                        .try_for_each(|line| self.line(line, area, color, (*width, style), *fill))
                }
                Figure::Arc {
                    area,
                    start,
                    sweep,
                    width,
                    color,
                    round,
                } => {
                    let (path, width) = ring(area, *width, *start, *sweep);
                    if width > 0. {
                        self.context.DrawGeometry(
                            &self.sketch(&path, [0.; 2])?,
                            &self.brush(color, area)?,
                            width,
                            self.ends(*round),
                        );
                    }
                    Ok(())
                }
                Figure::Columns {
                    area,
                    columns,
                    radius,
                    color,
                } => {
                    let brush = self.brush(color, area)?;
                    for column in columns {
                        let radius = radius.min(column.w.min(column.h) / 2.);
                        let shape = D2D1_ROUNDED_RECT {
                            rect: rect(column),
                            radiusX: radius,
                            radiusY: radius,
                        };
                        self.context.FillRoundedRectangle(&shape, &brush);
                    }
                    Ok(())
                }
                Figure::Outline {
                    area,
                    at,
                    outline,
                    fill,
                    stroke,
                } => self.outline(area, *at, outline, fill.as_ref(), stroke.as_ref()),
                Figure::Needle {
                    centre,
                    file,
                    pivot,
                    zoom,
                    angle,
                } => match self.images.get(file).and_then(Option::as_ref) {
                    Some(image) => {
                        let turn = turned(*centre, *pivot, *zoom, *angle, image.GetSize());
                        let mut before = Matrix3x2::identity();
                        self.context.GetTransform(&mut before);
                        // The scale of the screen is applied apart, after this.
                        self.context.SetTransform(&(turn * before));
                        self.context.DrawBitmap(
                            image,
                            None,
                            1.,
                            D2D1_INTERPOLATION_MODE_LINEAR,
                            None,
                            None,
                        );
                        // Nothing in between can fail and skip this.
                        self.context.SetTransform(&before);
                        Ok(())
                    }
                    None => self.shape(&broken(*centre), 0., None, Some((CRITICAL.into(), 1.))),
                },
                Figure::Image {
                    area,
                    file,
                    opacity,
                    fit,
                    ..
                } => match self.images.get(file).and_then(Option::as_ref) {
                    Some(image) => self.image(area, image, *opacity, *fit),
                    None => {
                        let side = |v| {
                            if area.w > 0. && area.h > 0. {
                                v
                            } else {
                                BROKEN
                            }
                        };
                        let area = Area {
                            w: side(area.w),
                            h: side(area.h),
                            ..*area
                        };
                        self.shape(&area, 0., None, Some((CRITICAL.into(), 1.)))
                    }
                },
                Figure::Cover {
                    area, opacity, fit, ..
                } => match &self.cover {
                    Some((_, Some(image))) => self.image(area, image, *opacity, *fit),
                    _ => Ok(()),
                },
                Figure::Backdrop { area, radius, .. } => {
                    if let Some(brush) = &item.backdrop {
                        let radius = radius.min(area.w.min(area.h) / 2.).max(0.);
                        let shape = D2D1_ROUNDED_RECT {
                            rect: rect(area),
                            radiusX: radius,
                            radiusY: radius,
                        };
                        self.context.FillRoundedRectangle(&shape, brush);
                    }
                    Ok(())
                }
                Figure::Styled { look, .. } if item.layers.is_empty() => {
                    self.clipped(&item.children, look)
                }
                Figure::Styled { .. } => {
                    for (image, offset) in &item.layers {
                        self.context.DrawImage(
                            image,
                            Some(offset),
                            None,
                            D2D1_INTERPOLATION_MODE_LINEAR,
                            D2D1_COMPOSITE_MODE_SOURCE_OVER,
                        );
                    }
                    Ok(())
                }
            }
        }
    }

    unsafe fn shape(
        &self,
        area: &Area,
        radius: f32,
        fill: Option<Paint>,
        border: Option<(Paint, f32)>,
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
                    .FillRoundedRectangle(&rounded(0.), &self.brush(&color, area)?);
            }
            if let Some((color, width)) = border {
                // Half of the box already covers it whole.
                let width = width.min(half);
                if width > 0. {
                    let (shape, brush) = (rounded(width / 2.), self.brush(&color, area)?);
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
        area: &Area,
        color: &Paint,
        (width, style): (f32, &ID2D1StrokeStyle1),
        fill: Option<(Paint, f32)>,
    ) -> Result<()> {
        let (Some(first), Some(last)) = (line.first(), line.last()) else {
            return Ok(());
        };
        let mut points: Vec<_> = line.iter().map(|&[x, y]| Vector2 { X: x, Y: y }).collect();
        // SAFETY: called between BeginDraw and EndDraw, with live resources.
        unsafe {
            let stroke = if width > 0. && color.visible() {
                Some(self.geometry(&points, false)?)
            } else {
                None
            };
            if let Some((color, base)) = fill {
                points.extend([last, first].map(|p| Vector2 { X: p[0], Y: base }));
                self.context.FillGeometry(
                    &self.geometry(&points, true)?,
                    &self.brush(&color, area)?,
                    None,
                );
            }
            if let Some(stroke) = stroke {
                self.context
                    .DrawGeometry(&stroke, &self.brush(color, area)?, width, style);
            }
        }
        Ok(())
    }

    fn ends(&self, round: bool) -> &ID2D1StrokeStyle1 {
        if round { &self.stroke } else { &self.flat }
    }

    unsafe fn outline(
        &self,
        area: &Area,
        at: [f32; 2],
        outline: &Outline,
        fill: Option<&Paint>,
        stroke: Option<&(Paint, f32)>,
    ) -> Result<()> {
        // SAFETY: called between BeginDraw and EndDraw, with live resources.
        unsafe {
            let path = self.sketch(outline.segments(), at)?;
            if let Some(color) = fill {
                self.context
                    .FillGeometry(&path, &self.brush(color, area)?, None);
            }
            if let Some((color, width)) = stroke {
                self.context
                    .DrawGeometry(&path, &self.brush(color, area)?, *width, &self.stroke);
            }
        }
        Ok(())
    }

    /// These segments, moved by `at`.
    unsafe fn sketch(&self, segments: &[Segment], at: [f32; 2]) -> Result<ID2D1PathGeometry1> {
        let point = |[x, y]: [f32; 2]| Vector2 {
            X: x + at[0],
            Y: y + at[1],
        };
        // SAFETY: the sink copies what it receives. Every figure that begins is
        // ended and the sink is closed before the geometry is used.
        unsafe {
            let path = self.factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.SetFillMode(D2D1_FILL_MODE_WINDING);
            let (mut start, mut open) = (point([0.; 2]), false);
            for segment in segments {
                if let Segment::Move(_) | Segment::Close = segment {
                    if open {
                        sink.EndFigure(match segment {
                            Segment::Close => D2D1_FIGURE_END_CLOSED,
                            _ => D2D1_FIGURE_END_OPEN,
                        });
                        open = false;
                    }
                } else if !open {
                    // Here and not in `Move`, because a figure may also begin
                    // right after closing the previous one.
                    sink.BeginFigure(start, D2D1_FIGURE_BEGIN_FILLED);
                    open = true;
                }
                match *segment {
                    Segment::Move(to) => start = point(to),
                    Segment::Line(to) => sink.AddLine(point(to)),
                    Segment::Quadratic([control, to]) => {
                        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                            point1: point(control),
                            point2: point(to),
                        });
                    }
                    Segment::Cubic([first, second, to]) => sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                        point1: point(first),
                        point2: point(second),
                        point3: point(to),
                    }),
                    Segment::Arc {
                        radii: [width, height],
                        turn,
                        large,
                        clockwise,
                        to,
                    } => sink.AddArc(&D2D1_ARC_SEGMENT {
                        point: point(to),
                        size: D2D_SIZE_F { width, height },
                        rotationAngle: turn,
                        sweepDirection: if clockwise {
                            D2D1_SWEEP_DIRECTION_CLOCKWISE
                        } else {
                            D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE
                        },
                        arcSize: if large {
                            D2D1_ARC_SIZE_LARGE
                        } else {
                            D2D1_ARC_SIZE_SMALL
                        },
                    }),
                    Segment::Close => {}
                }
            }
            if open {
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            sink.Close()?;
            Ok(path)
        }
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

    unsafe fn image(
        &self,
        area: &Area,
        image: &ID2D1Bitmap1,
        opacity: f32,
        fit: Fit,
    ) -> Result<()> {
        let sized = area.w > 0. && area.h > 0.;
        // SAFETY: called between BeginDraw and EndDraw, with live resources. The
        // rectangles outlive the call that reads them.
        unsafe {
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

    /// `area` is what a gradient spans.
    unsafe fn brush(&self, paint: &Paint, area: &Area) -> Result<ID2D1Brush> {
        // SAFETY: the structures outlive the calls that read them.
        unsafe {
            let Gradient { angle, stops } = match paint {
                Paint::Solid(color) => {
                    return self
                        .context
                        .CreateSolidColorBrush(&plain(*color), None)?
                        .cast();
                }
                Paint::Gradient(gradient) => gradient,
            };
            let stops: Vec<_> = stops
                .iter()
                .flatten()
                .map(|(position, color)| D2D1_GRADIENT_STOP {
                    position: *position,
                    color: plain(*color),
                })
                .collect();
            // Through this interface the colours are mixed premultiplied, so
            // one that fades out does not turn grey.
            let stops = self.context.CreateGradientStopCollection(
                &stops,
                D2D1_COLOR_SPACE_SRGB,
                D2D1_COLOR_SPACE_SRGB,
                D2D1_BUFFER_PRECISION_8BPC_UNORM,
                D2D1_EXTEND_MODE_CLAMP,
                D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED,
            )?;
            let (x, y) = (area.x + area.w / 2., area.y + area.h / 2.);
            let Some(angle) = angle else {
                let shape = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                    center: Vector2 { X: x, Y: y },
                    gradientOriginOffset: Vector2 { X: 0., Y: 0. },
                    radiusX: area.w / 2.,
                    radiusY: area.h / 2.,
                };
                let brush = self
                    .context
                    .CreateRadialGradientBrush(&shape, None, &stops)?;
                return brush.cast();
            };
            let (sin, cos) = angle.to_radians().sin_cos();
            // Far enough for the first and last colours to touch the corners.
            let reach = ((area.w * cos).abs() + (area.h * sin).abs()) / 2.;
            let end = |side: f32| Vector2 {
                X: x + cos * reach * side,
                Y: y + sin * reach * side,
            };
            let shape = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: end(-1.),
                endPoint: end(1.),
            };
            self.context
                .CreateLinearGradientBrush(&shape, None, &stops)?
                .cast()
        }
    }

    /// Places the glyphs of a text and works out where they fall.
    fn lay(
        &self,
        area: &Area,
        text: &str,
        font: &Font,
        [align, valign]: [Align; 2],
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
        // Without a height the line hangs from, centres on or sits on `area.y`.
        let room = if area.h > 0. { area.h } else { 0. };
        let y = match valign {
            Align::Start => area.y,
            Align::Center => area.y + (room - metrics.height) / 2.,
            Align::End => area.y + room - metrics.height,
        };
        let measured = Area {
            x,
            y,
            w: if free { width } else { area.w },
            h: if area.h > 0. { area.h } else { metrics.height },
        };
        let laid = Laid {
            layout,
            origin: Vector2 { X: x, Y: y },
            area: measured,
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
            y: y.min(area.y) - spare,
            w: measured.w + spare * 2.,
            h: measured.h + spare * 2.,
        };
        Ok((laid, bounds))
    }

    /// Decodes an image completely, which leaves its file free.
    /// `most` is the longest side that is kept.
    fn load(&self, file: &Path, most: Option<u32>) -> Result<ID2D1Bitmap1> {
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
            self.decode(&wic, &decoder, most)
        }
    }

    /// The same for an image that is already in memory. It is made smaller,
    /// because players may send enormous ones.
    fn load_cover(&self, data: &[u8]) -> Result<ID2D1Bitmap1> {
        // SAFETY: as in `load`. The stream reads `data`, and everything that
        // uses it is gone when this returns.
        unsafe {
            let wic: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let stream = wic.CreateStream()?;
            stream.InitializeFromMemory(data)?;
            let decoder = wic.CreateDecoderFromStream(
                &stream,
                std::ptr::null(),
                WICDecodeMetadataCacheOnLoad,
            )?;
            self.decode(&wic, &decoder, Some(MAX_COVER))
        }
    }

    /// `most` is the longest side that is kept.
    unsafe fn decode(
        &self,
        wic: &IWICImagingFactory,
        decoder: &IWICBitmapDecoder,
        most: Option<u32>,
    ) -> Result<ID2D1Bitmap1> {
        // SAFETY: called with live objects, and every argument outlives the call
        // that reads it.
        unsafe {
            // The extension says nothing about the content, and Windows may have
            // codecs for many other formats.
            let format = decoder.GetContainerFormat()?;
            if format != GUID_ContainerFormatPng && format != GUID_ContainerFormatJpeg {
                return Err(WINCODEC_ERR_UNKNOWNIMAGEFORMAT.into());
            }
            let frame = decoder.GetFrame(0)?;
            let (mut w, mut h) = (0, 0);
            frame.GetSize(&mut w, &mut h)?;
            // The scaler reads by rows, so a photo that is made smaller may be
            // larger: cameras give more than 4096.
            let limit = if most.is_some() {
                MAX_IMAGE * 2
            } else {
                MAX_IMAGE
            };
            if w.max(h) > limit {
                return Err(WINCODEC_ERR_IMAGESIZEOUTOFRANGE.into());
            }
            let mut source: IWICBitmapSource = frame.cast()?;
            if let Some(most) = most.filter(|most| w.max(h) > *most) {
                let scaler = wic.CreateBitmapScaler()?;
                let side = |v: u32| (v * most / w.max(h)).max(1);
                scaler.Initialize(&source, side(w), side(h), WICBitmapInterpolationModeFant)?;
                source = scaler.cast()?;
            }
            self.convert(wic, &source)
        }
    }

    /// The pixels of a decoded image, in a bitmap of Direct2D.
    unsafe fn convert(
        &self,
        wic: &IWICImagingFactory,
        source: &IWICBitmapSource,
    ) -> Result<ID2D1Bitmap1> {
        // SAFETY: called with live objects, and every argument outlives the call
        // that reads it.
        unsafe {
            let converter = wic.CreateFormatConverter()?;
            converter.Initialize(
                source,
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

    /// A bitmap of `size` pixels that can be drawn on and then drawn.
    fn target(&self, size: (u32, u32)) -> Result<ID2D1Bitmap1> {
        let size = D2D_SIZE_U {
            width: size.0,
            height: size.1,
        };
        let properties = D2D1_BITMAP_PROPERTIES1 {
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
            ..BITMAP
        };
        // SAFETY: the properties outlive the call and there is no source.
        unsafe { self.context.CreateBitmap(size, None, 0, &properties) }
    }

    /// The background of a monitor, smaller, blurred by `blur` physical pixels
    /// and with its saturation multiplied.
    fn frost(&self, wall: &Wall, blur: f32, saturation: f32) -> Result<ID2D1Bitmap1> {
        let monitor = (wall.monitor.width(), wall.monitor.height());
        let size = wallpaper::reduced(monitor, wallpaper::LIMIT).ok_or(E_INVALIDARG)?;
        let plain: ID2D1Image = self.compose(wall, size)?.cast()?;
        let frosted = self.target(size)?;
        // The blur is half of its spread, as in `effects`, and in the pixels
        // of the smaller background.
        let deviation = (blur / 2. * size.0 as f32 / monitor.0 as f32).min(250.);
        // SAFETY: called outside of any BeginDraw, and this one is paired with
        // its EndDraw. The properties have the type and the size that each
        // effect documents.
        unsafe {
            let mut image = plain;
            if deviation > 0. {
                let effect = self.context.CreateEffect(&CLSID_D2D1GaussianBlur)?;
                effect.SetInput(0, &image, true);
                let index = D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32;
                effect.SetValue(index, D2D1_PROPERTY_TYPE_FLOAT, &deviation.to_ne_bytes())?;
                // The edges are not faded into transparency.
                let index = D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32;
                let mode = D2D1_BORDER_MODE_HARD.0.to_ne_bytes();
                effect.SetValue(index, D2D1_PROPERTY_TYPE_ENUM, &mode)?;
                image = effect.GetOutput()?;
            }
            if saturation != 1. {
                let effect = self.context.CreateEffect(&CLSID_D2D1ColorMatrix)?;
                effect.SetInput(0, &image, true);
                let matrix = floats(&wallpaper::saturation(saturation));
                let index = D2D1_COLORMATRIX_PROP_COLOR_MATRIX.0 as u32;
                effect.SetValue(index, D2D1_PROPERTY_TYPE_MATRIX_5X4, &matrix)?;
                let index = D2D1_COLORMATRIX_PROP_CLAMP_OUTPUT.0 as u32;
                effect.SetValue(index, D2D1_PROPERTY_TYPE_BOOL, &BOOL(1).0.to_ne_bytes())?;
                image = effect.GetOutput()?;
            }
            self.context.SetTarget(&frosted);
            self.context.SetDpi(96., 96.);
            self.context.BeginDraw();
            self.context.DrawImage(
                &image,
                None,
                None,
                D2D1_INTERPOLATION_MODE_LINEAR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            );
            let ended = self.context.EndDraw(None, None);
            self.context.SetTarget(None);
            ended?;
        }
        Ok(frosted)
    }

    /// The background of a monitor in a bitmap of `size` pixels, as Windows
    /// paints it. A picture that cannot be read leaves only the colour.
    fn compose(&self, wall: &Wall, size: (u32, u32)) -> Result<ID2D1Bitmap1> {
        let ratio = (
            size.0 as f32 / wall.monitor.width() as f32,
            size.1 as f32 / wall.monitor.height() as f32,
        );
        let picture = match &wall.picture {
            Some(Source::File(file, _)) => self
                .picture(file, wall, ratio)
                .inspect_err(|e| {
                    eprintln!("HW Monitor: widgets: no se pudo leer el fondo de pantalla: {e}");
                })
                .ok()
                .flatten(),
            _ => None,
        };
        let bitmap = self.target(size)?;
        // SAFETY: called outside of any BeginDraw, and this one is paired with
        // its EndDraw.
        unsafe {
            self.context.SetTarget(&bitmap);
            self.context.SetDpi(96., 96.);
            self.context.BeginDraw();
            self.context.Clear(Some(&plain(wall.color)));
            let drawn = match (&wall.picture, &picture) {
                (Some(Source::Sample { light }), _) => self.spots(*light, size),
                (_, Some((image, placement))) => self.place(image, placement, ratio, size),
                _ => Ok(()),
            };
            let ended = self.context.EndDraw(None, None);
            self.context.SetTarget(None);
            ended.and(drawn)?;
        }
        Ok(bitmap)
    }

    /// The picture of a wall, about as small as it is seen once the background
    /// is `ratio` times smaller, and where it goes. Unlike the images of the
    /// skins, it can be in any format that Windows reads.
    fn picture(
        &self,
        file: &Path,
        wall: &Wall,
        ratio: (f32, f32),
    ) -> Result<Option<(ID2D1Bitmap1, Placement)>> {
        // SAFETY: as in `load`.
        unsafe {
            let wic: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let decoder = wic.CreateDecoderFromFilename(
                &HSTRING::from(file),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnLoad,
            )?;
            let frame = decoder.GetFrame(0)?;
            let (mut w, mut h) = (0, 0);
            frame.GetSize(&mut w, &mut h)?;
            let placement = wallpaper::placed(wall.position, (w, h), &wall.monitor, &wall.desktop);
            let Some(placement) = placement else {
                return Ok(None);
            };
            // No more than twice the background: what goes beyond the monitor
            // is not seen, and everything is blurred.
            let seen = (
                placement.rect.width() as f32 * ratio.0,
                placement.rect.height() as f32 * ratio.1,
            );
            let fit = (2. * wallpaper::LIMIT as f32 / seen.0.max(seen.1)).min(1.);
            let side = |v: f32| ((v * fit).round() as u32).max(1);
            let mut source: IWICBitmapSource = frame.cast()?;
            // Direct2D makes it larger when it is drawn.
            if side(seen.0) < w || side(seen.1) < h {
                let scaler = wic.CreateBitmapScaler()?;
                let (to_w, to_h) = (side(seen.0).min(w), side(seen.1).min(h));
                scaler.Initialize(&source, to_w, to_h, WICBitmapInterpolationModeFant)?;
                source = scaler.cast()?;
            }
            Ok(Some((self.convert(&wic, &source)?, placement)))
        }
    }

    /// Draws a picture where it goes on a background `ratio` times smaller
    /// than its monitor.
    unsafe fn place(
        &self,
        image: &ID2D1Bitmap1,
        placement: &Placement,
        ratio: (f32, f32),
        size: (u32, u32),
    ) -> Result<()> {
        let at = placement.rect;
        let to = D2D_RECT_F {
            left: at.left as f32 * ratio.0,
            top: at.top as f32 * ratio.1,
            right: at.right as f32 * ratio.0,
            bottom: at.bottom as f32 * ratio.1,
        };
        // SAFETY: called between BeginDraw and EndDraw, with live resources.
        // The structures outlive the calls that read them.
        unsafe {
            if !placement.repeat {
                self.context.DrawBitmap(
                    image,
                    Some(&to),
                    1.,
                    D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                    None,
                    None,
                );
                return Ok(());
            }
            let pixels = image.GetSize();
            let tiles = D2D1_BITMAP_BRUSH_PROPERTIES1 {
                extendModeX: D2D1_EXTEND_MODE_WRAP,
                extendModeY: D2D1_EXTEND_MODE_WRAP,
                interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR,
            };
            let placed = D2D1_BRUSH_PROPERTIES {
                opacity: 1.,
                transform: Matrix3x2 {
                    M11: (to.right - to.left) / pixels.width,
                    M12: 0.,
                    M21: 0.,
                    M22: (to.bottom - to.top) / pixels.height,
                    M31: to.left,
                    M32: to.top,
                },
            };
            let brush = self
                .context
                .CreateBitmapBrush(image, Some(&tiles), Some(&placed))?;
            let all = D2D_RECT_F {
                left: 0.,
                top: 0.,
                right: size.0 as f32,
                bottom: size.1 as f32,
            };
            self.context.FillRectangle(&all, &brush);
        }
        Ok(())
    }

    /// Soft spots of colour, in place of a real background.
    unsafe fn spots(&self, light: bool, size: (u32, u32)) -> Result<()> {
        let spots = if light { &LIGHT_SPOTS } else { &DARK_SPOTS };
        let (w, h) = (size.0 as f32, size.1 as f32);
        for ([x, y], radius, color) in spots {
            let mut clear = *color;
            clear.0[3] = 0;
            let mut stops = [None; MAX_STOPS];
            (stops[0], stops[1]) = (Some((0., *color)), Some((1., clear)));
            let paint = Paint::Gradient(Gradient { angle: None, stops });
            let radius = radius * w;
            let area = Area {
                x: x * w - radius,
                y: y * h - radius,
                w: radius * 2.,
                h: radius * 2.,
            };
            // SAFETY: called between BeginDraw and EndDraw, with live resources.
            unsafe {
                let ellipse = D2D1_ELLIPSE {
                    point: Vector2 { X: x * w, Y: y * h },
                    radiusX: radius,
                    radiusY: radius,
                };
                self.context
                    .FillEllipse(&ellipse, &self.brush(&paint, &area)?);
            }
        }
        Ok(())
    }

    /// The flat glass with its edge bent like a lens `width` wide, in the same
    /// place. Made in physical pixels, apart from the drawing: the effect then
    /// sees whole bitmaps and no resolution changes.
    fn bend(
        &self,
        flat: &ID2D1BitmapBrush1,
        area: &Area,
        radius: f32,
        width: f32,
        scale: f32,
    ) -> Result<ID2D1Brush> {
        let size = (
            (area.w * scale).ceil().max(1.) as u32,
            (area.h * scale).ceil().max(1.) as u32,
        );
        let (map, spread) = lens(size, radius * scale, width * scale);
        // From the logical pixels of the widget to those of the bitmaps.
        let corner = Matrix3x2 {
            M11: scale,
            M12: 0.,
            M21: 0.,
            M22: scale,
            M31: -area.x * scale,
            M32: -area.y * scale,
        };
        // SAFETY: `prepare` is called outside of any BeginDraw, and each one
        // here is paired with its EndDraw. The map outlives the call that
        // copies it, and has `size.0` pixels of 4 bytes in each row. The
        // properties have the type and the size that the effect documents.
        unsafe {
            let plain = self.target(size)?;
            self.context.SetTarget(&plain);
            self.context.SetDpi(96., 96.);
            self.context.BeginDraw();
            self.context.SetTransform(&corner);
            self.context.FillRectangle(&rect(area), flat);
            self.context.SetTransform(&Matrix3x2::identity());
            let ended = self.context.EndDraw(None, None);
            self.context.SetTarget(None);
            ended?;
            let pixels = D2D_SIZE_U {
                width: size.0,
                height: size.1,
            };
            let map = self.context.CreateBitmap(
                pixels,
                Some(map.as_ptr().cast()),
                size.0 * 4,
                &BITMAP,
            )?;
            let effect = self.context.CreateEffect(&CLSID_D2D1DisplacementMap)?;
            effect.SetInput(0, &plain.cast::<ID2D1Image>()?, true);
            effect.SetInput(1, &map.cast::<ID2D1Image>()?, true);
            let index = D2D1_DISPLACEMENTMAP_PROP_SCALE.0 as u32;
            effect.SetValue(index, D2D1_PROPERTY_TYPE_FLOAT, &spread.to_ne_bytes())?;
            for (index, channel) in [
                (
                    D2D1_DISPLACEMENTMAP_PROP_X_CHANNEL_SELECT,
                    D2D1_CHANNEL_SELECTOR_R,
                ),
                (
                    D2D1_DISPLACEMENTMAP_PROP_Y_CHANNEL_SELECT,
                    D2D1_CHANNEL_SELECTOR_G,
                ),
            ] {
                let channel = channel.0.to_ne_bytes();
                effect.SetValue(index.0 as u32, D2D1_PROPERTY_TYPE_ENUM, &channel)?;
            }
            let bent = self.target(size)?;
            self.context.SetTarget(&bent);
            self.context.SetDpi(96., 96.);
            self.context.BeginDraw();
            self.context.DrawImage(
                &effect.GetOutput()?,
                None,
                None,
                D2D1_INTERPOLATION_MODE_LINEAR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            );
            let ended = self.context.EndDraw(None, None);
            self.context.SetTarget(None);
            ended?;
            let edges = D2D1_BITMAP_BRUSH_PROPERTIES1 {
                extendModeX: D2D1_EXTEND_MODE_CLAMP,
                extendModeY: D2D1_EXTEND_MODE_CLAMP,
                interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR,
            };
            let placed = D2D1_BRUSH_PROPERTIES {
                opacity: 1.,
                transform: Matrix3x2 {
                    M11: 1. / scale,
                    M12: 0.,
                    M21: 0.,
                    M22: 1. / scale,
                    M31: area.x,
                    M32: area.y,
                },
            };
            let brush = self
                .context
                .CreateBitmapBrush(&bent, Some(&edges), Some(&placed))?;
            brush.cast()
        }
    }

    /// A brush with the blurred background behind a widget, already placed.
    /// `None` if that background could not be made.
    fn cut(&self, behind: &Behind, key: Key, scale: f32) -> Result<Option<ID2D1BitmapBrush1>> {
        let frost = self
            .frosts
            .iter()
            .find(|f| f.key == key && f.wall == behind.wall);
        let Some(bitmap) = frost.and_then(|f| f.bitmap.as_ref()) else {
            return Ok(None);
        };
        // SAFETY: no pointers involved.
        let size = unsafe { bitmap.GetPixelSize() };
        let monitor = &behind.wall.monitor;
        let ratio = (
            size.width as f32 / monitor.width() as f32,
            size.height as f32 / monitor.height() as f32,
        );
        // From the pixels of the background to the logical ones of the widget.
        let [x, y] = behind.origin;
        let placed = D2D1_BRUSH_PROPERTIES {
            opacity: 1.,
            transform: Matrix3x2 {
                M11: 1. / (ratio.0 * scale),
                M12: 0.,
                M21: 0.,
                M22: 1. / (ratio.1 * scale),
                M31: -x / scale,
                M32: -y / scale,
            },
        };
        let edges = D2D1_BITMAP_BRUSH_PROPERTIES1 {
            extendModeX: D2D1_EXTEND_MODE_CLAMP,
            extendModeY: D2D1_EXTEND_MODE_CLAMP,
            interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR,
        };
        // SAFETY: the structures outlive the call that reads them.
        let brush = unsafe {
            self.context
                .CreateBitmapBrush(bitmap, Some(&edges), Some(&placed))?
        };
        Ok(Some(brush))
    }
}

/// Centre and radius, as parts of the width and height of the background, and
/// colour of the spots of the sample.
type Spot = ([f32; 2], f32, Rgba);
const DARK_SPOTS: [Spot; 5] = [
    ([0.18, 0.2], 0.42, Rgba([37, 99, 235, 255])),
    ([0.82, 0.18], 0.36, Rgba([147, 51, 234, 255])),
    ([0.42, 0.62], 0.2, Rgba([14, 165, 233, 230])),
    ([0.6, 0.42], 0.17, Rgba([236, 72, 153, 210])),
    ([0.78, 0.86], 0.38, Rgba([13, 148, 136, 255])),
];
const LIGHT_SPOTS: [Spot; 5] = [
    ([0.18, 0.2], 0.42, Rgba([147, 197, 253, 255])),
    ([0.82, 0.18], 0.36, Rgba([216, 180, 254, 255])),
    ([0.42, 0.62], 0.2, Rgba([125, 211, 252, 230])),
    ([0.6, 0.42], 0.17, Rgba([251, 182, 206, 230])),
    ([0.78, 0.86], 0.38, Rgba([153, 246, 228, 255])),
];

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

/// How far the outer pixel of a lens edge reaches in, as a part of its width.
const BEND: f32 = 1.0;

/// The displacement map of a lens edge `width` wide around a rounded rectangle
/// of `size` pixels, as rows of BGRA, and the scale that turns its colours back
/// into pixels. Red moves across and green down. Each pixel of the edge shows
/// the background from further in, more the closer it is to the rim, so the
/// edge magnifies like the rounded side of a lens.
fn lens(size: (u32, u32), radius: f32, width: f32) -> (Vec<u8>, f32) {
    let (w, h) = (size.0 as f32, size.1 as f32);
    let half = [w / 2., h / 2.];
    let radius = radius.clamp(0., half[0].min(half[1]));
    let reach = (width * BEND).max(0.5);
    let scale = reach * 2.;
    let mut map = Vec::with_capacity(size.0 as usize * size.1 as usize * 4);
    for y in 0..size.1 {
        for x in 0..size.0 {
            let from = [x as f32 + 0.5 - half[0], y as f32 + 0.5 - half[1]];
            // Distance past the straight part of each side, as in the usual
            // distance to a rounded rectangle.
            let q = [0, 1].map(|i| from[i].abs() - (half[i] - radius));
            let corner = (q[0].max(0.).powi(2) + q[1].max(0.).powi(2)).sqrt();
            let depth = radius - corner - q[0].max(q[1]).min(0.);
            let out = if q[0] > 0. && q[1] > 0. {
                [q[0] / corner, q[1] / corner]
            } else if q[0] > q[1] {
                [1., 0.]
            } else {
                [0., 1.]
            };
            let out = [out[0].copysign(from[0]), out[1].copysign(from[1])];
            let left = 1. - (depth / width.max(f32::EPSILON)).clamp(0., 1.);
            let moved = reach * left * left;
            let [r, g] = [0, 1].map(|i| {
                let colour = 0.5 - out[i] * moved / scale;
                (colour * 255.).round().clamp(0., 255.) as u8
            });
            map.extend([128, g, r, 255]);
        }
    }
    (map, scale)
}

fn floats(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_ne_bytes()).collect()
}

fn plain(color: Rgba) -> D2D1_COLOR_F {
    let [r, g, b, a] = color.0.map(|v| f32::from(v) / 255.);
    D2D1_COLOR_F { r, g, b, a }
}

/// Everything that these items paint once they have their look.
fn spread(items: &[Item], look: &Look) -> Area {
    let edges = |a: &Area| [a.x, a.y, a.x + a.w, a.y + a.h];
    let mut all = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for item in items {
        let [l, t, r, b] = edges(&item.bounds);
        all = [all[0].min(l), all[1].min(t), all[2].max(r), all[3].max(b)];
    }
    if let Some((clip, _)) = &look.clip {
        let [l, t, r, b] = edges(clip);
        all = [all[0].max(l), all[1].max(t), all[2].min(r), all[3].min(b)];
    }
    let [l, t, r, b] = all;
    // What fades out reaches three deviations, which are half of the blur.
    let outline = look.outline.map_or(0., |(_, width)| width.ceil() + 1.);
    let margin = outline.max(look.blur * 1.5);
    let mut side = [margin; 4];
    if let Some(shadow) = &look.shadow {
        let [x, y] = shadow.offset;
        let far = outline + shadow.blur * 1.5;
        side = [far - x, far - y, far + x, far + y].map(|v| v.max(margin));
    }
    Area {
        x: l - side[0],
        y: t - side[1],
        w: (r - l + side[0] + side[2]).max(0.),
        h: (b - t + side[1] + side[3]).max(0.),
    }
}

fn touch(a: &Area, b: &Area) -> bool {
    // The same spare pixel as in `pixels`, whatever the scale.
    const SPARE: f32 = 2.;
    a.x - SPARE < b.x + b.w
        && b.x < a.x + a.w + SPARE
        && a.y - SPARE < b.y + b.h
        && b.y < a.y + a.h + SPARE
}

/// The smallest area with all these points. A coordinate that is not a number is
/// skipped.
fn around(points: impl Iterator<Item = [f32; 2]>) -> Area {
    let [l, t, r, b] = points.fold(
        [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
        |[l, t, r, b], [x, y]| [l.min(x), t.min(y), r.max(x), b.max(y)],
    );
    Area {
        x: l,
        y: t,
        w: r - l,
        h: b - t,
    }
}

/// With this margin on every side.
fn grown(area: &Area, margin: f32) -> Area {
    Area {
        x: area.x - margin,
        y: area.y - margin,
        w: area.w + margin * 2.,
        h: area.h + margin * 2.,
    }
}

/// The middle of the stroke of a ring inside an area, and its width.
fn ring(area: &Area, width: f32, start: f32, sweep: f32) -> (Vec<Segment>, f32) {
    let side = area.w.min(area.h);
    // Half of the radius in each direction already covers the whole circle.
    let width = width.min(side / 2.);
    let radius = (side - width) / 2.;
    let (x, y) = (area.x + area.w / 2., area.y + area.h / 2.);
    let at = |part: f32| {
        let (sin, cos) = (start + sweep * part).to_radians().sin_cos();
        [x + sin * radius, y - cos * radius]
    };
    // An arc cannot come back to where it began, so there are two halves.
    let arc = |part| Segment::Arc {
        radii: [radius; 2],
        turn: 0.,
        large: false,
        clockwise: sweep > 0.,
        to: at(part),
    };
    let mut path = vec![Segment::Move(at(0.)), arc(0.5), arc(1.)];
    if sweep.abs() >= 360. {
        path.push(Segment::Close);
    }
    (path, width)
}

/// From the pixels of an image to where a needle has them. `pivot` goes to
/// `centre`.
fn turned(
    centre: [f32; 2],
    pivot: Option<[f32; 2]>,
    zoom: f32,
    angle: f32,
    size: D2D_SIZE_F,
) -> Matrix3x2 {
    let [x, y] = pivot.unwrap_or([size.width / 2., size.height / 2.]);
    Matrix3x2::translation(-x, -y)
        * Matrix3x2::scale(zoom, zoom)
        * Matrix3x2::rotation(angle)
        * Matrix3x2::translation(centre[0], centre[1])
}

/// Where the warning of an unreadable needle goes.
fn broken([x, y]: [f32; 2]) -> Area {
    Area {
        x: x - BROKEN / 2.,
        y: y - BROKEN / 2.,
        w: BROKEN,
        h: BROKEN,
    }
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
    use crate::widgets::scene::Shadow;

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
            fill: Some(Rgba(fill).into()),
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
                color: Rgba([255; 4]).into(),
                align,
                valign: Align::Start,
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
                border: Some((Rgba([255, 0, 0, 255]).into(), 2.)),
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
            fill: Some(Rgba([255, 0, 0, 255]).into()),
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
                area: Area::default(),
                lines: vec![vec![[5., 10.5], [20., 10.5], [35., 10.5]]],
                color: Rgba([255, 0, 0, alpha]).into(),
                width,
                round: true,
                fill,
            };
            let canvas = painter.draw((40, 30), 1., &[figure], &[]).unwrap();
            [(20, 10), (20, 11), (20, 15), (20, 25), (20, 5)].map(|(x, y)| pixel(canvas, x, y))
        };
        let fill = Some((Rgba([0, 0, 255, 255]).into(), 20.));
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
            slide: false,
        }
    }

    #[test]
    fn only_the_newest_photos_stay_in_memory() {
        let dir = tempfile::tempdir().unwrap();
        let photos: Vec<PathBuf> = (0..6)
            .map(|i| {
                let file = dir.path().join(format!("{i}.png"));
                flag(&file);
                file
            })
            .collect();
        let slide = |file: &PathBuf| Figure::Image {
            area: area(0., 0., 4., 4.),
            file: file.clone(),
            opacity: 1.,
            fit: Fit::Fill,
            slide: true,
        };
        let mut easel = Easel::new();
        // What is on screen stays, even past the limit.
        let all: Vec<Figure> = photos.iter().map(slide).collect();
        easel.draw((8, 8), 1., &all, &[]).unwrap();
        assert_eq!(easel.painter.photos.len(), 6);
        // The oldest ones that are no longer shown go away.
        easel.draw((8, 8), 1., &[slide(&photos[0])], &[]).unwrap();
        let kept = |i: usize| easel.painter.images.contains_key(&photos[i]);
        assert_eq!(
            (0..6).map(kept).collect::<Vec<_>>(),
            [true, false, false, true, true, true]
        );
        // A forgotten one is read again, and other images do not count.
        let canvas = easel.draw((8, 8), 1., &[slide(&photos[1])], &[]).unwrap();
        assert_eq!(pixel(canvas, 0, 0), RED);
        easel
            .draw((8, 8), 1., &[picture(&photos[2], 4., Fit::Fill)], &[])
            .unwrap();
        assert_eq!(easel.painter.photos.len(), 4);
        assert!(easel.painter.images.contains_key(&photos[2]));
        // A photo larger than other images can be is made smaller.
        let wide = dir.path().join("wide.png");
        image::RgbaImage::from_pixel(6000, 3, image::Rgba([255, 0, 0, 255]))
            .save(&wide)
            .unwrap();
        let canvas = easel.draw((8, 8), 1., &[slide(&wide)], &[]).unwrap();
        assert_eq!(pixel(canvas, 0, 0), RED);
        let image = easel.painter.images[&wide].as_ref().unwrap();
        // SAFETY: reads the size of a live bitmap.
        let size = unsafe { image.GetPixelSize() };
        assert_eq!((size.width, size.height), (MAX_PHOTO, 1));
        // As a plain image it is too large.
        assert!(easel.painter.load(&wide, None).is_err());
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
    fn covers_are_decoded_once_and_bad_ones_are_not_seen() {
        let mut png = std::io::Cursor::new(Vec::new());
        let green = image::Rgba([0, 255, 0, 255]);
        image::RgbaImage::from_pixel(1024, 512, green)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let area = Area {
            x: 0.,
            y: 0.,
            w: 8.,
            h: 8.,
        };
        let figure = |id, data: &[u8]| Figure::Cover {
            area,
            cover: std::sync::Arc::new(crate::sources::music::Cover {
                id,
                data: data.into(),
            }),
            opacity: 1.,
            fit: Fit::Cover,
        };
        let mut painter = Painter::new().unwrap();
        let mut surface = painter.surface((8, 8)).unwrap();
        let mut draw = |figure: Figure| {
            painter.draw(&mut surface, 1., &[figure], &[]).unwrap();
            let size = painter.cover.as_ref().and_then(|(_, image)| image.clone());
            // SAFETY: no pointers involved.
            let size = size.map(|image| unsafe { image.GetPixelSize() });
            let pixel = surface.canvas().pixels()[..4].to_vec();
            (size.map(|s| (s.width, s.height)), pixel)
        };
        let good = figure(1, png.get_ref());
        assert_eq!(draw(good), (Some((512, 256)), vec![0, 255, 0, 255]));
        assert_eq!(draw(figure(2, b"no")), (None, vec![0; 4]));
    }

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

    /// First and last rows with ink.
    fn ink_rows(canvas: &Canvas) -> Option<(i32, i32)> {
        let rows = (0..canvas.size.1)
            .filter(|&y| (0..canvas.size.0).any(|x| pixel(canvas, x, y)[3] > 40))
            .collect::<Vec<_>>();
        Some((*rows.first()?, *rows.last()?))
    }

    #[test]
    fn text_hangs_from_centres_on_or_sits_on_its_y() {
        let mut painter = Easel::new();
        let mut draw = |h: f32, valign| {
            let figure = Figure::Text {
                area: Area {
                    x: 0.,
                    y: 50.,
                    w: 0.,
                    h,
                },
                text: "0000".into(),
                font: Font {
                    family: "Geist Mono".into(),
                    size: 20.,
                    weight: 400,
                    italic: false,
                },
                color: Rgba([255; 4]).into(),
                align: Align::Start,
                valign,
                wrap: false,
            };
            ink_rows(painter.draw((100, 100), 1., &[figure], &[]).unwrap()).unwrap()
        };
        let top = draw(0., Align::Start);
        let centre = draw(0., Align::Center);
        let bottom = draw(0., Align::End);
        assert!(top.0 >= 50, "{top:?}");
        assert!(bottom.1 <= 50, "{bottom:?}");
        // The ink of a centred line straddles y, a little lower because digits have no descent.
        assert!(centre.0 < 50 && centre.1 > 50, "{centre:?}");
        let (shift_a, shift_b) = (top.0 - centre.0, centre.0 - bottom.0);
        assert!(
            (shift_a - shift_b).abs() <= 1,
            "{top:?} {centre:?} {bottom:?}"
        );
        // Inside a box, the middle of the box plays the part of y.
        let boxed = draw(40., Align::Center);
        assert_eq!((boxed.0 - centre.0, boxed.1 - centre.1), (20, 20));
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
            color: Rgba([255; 4]).into(),
            align: Align::Start,
            valign: Align::Start,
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

    fn red() -> Paint {
        Rgba([255, 0, 0, 255]).into()
    }

    fn arc(start: f32, sweep: f32, width: f32, round: bool) -> Figure {
        Figure::Arc {
            area: area(0., 5., 60., 50.),
            start,
            sweep,
            width,
            color: red(),
            round,
        }
    }

    #[test]
    fn rings_cover_their_part_of_the_circle() {
        let mut easel = Easel::new();
        let mut draw = |figure, points: &[(i32, i32)]| -> Vec<bool> {
            let canvas = easel.draw((60, 60), 1., &[figure], &[]).unwrap();
            let seen = points.iter().map(|&(x, y)| match pixel(canvas, x, y) {
                RED => true,
                NONE => false,
                other => panic!("({x}, {y}): {other:?}"),
            });
            seen.collect()
        };
        // The circle has a radius of 25 and its centre in (30, 30).
        let cross = [(30, 8), (51, 30), (30, 51), (8, 30)];
        assert_eq!(draw(arc(0., 360., 8., false), &cross), [true; 4]);
        assert_eq!(draw(arc(77., -360., 8., true), &cross), [true; 4]);
        assert_eq!(
            draw(arc(0., 360., 8., false), &[(30, 30), (30, 15), (0, 30)]),
            [false; 3]
        );
        // Both halves, on either side of the cuts at the top and the bottom.
        let sides = [(32, 8), (51, 30), (32, 51), (27, 51), (8, 30), (27, 8)];
        let right = [true, true, true, false, false, false];
        assert_eq!(draw(arc(0., 180., 8., false), &sides), right);
        assert_eq!(draw(arc(180., -180., 8., false), &sides), right);
        assert_eq!(draw(arc(0., -180., 8., false), &sides), right.map(|v| !v));
        // Round ends go half of the width further.
        assert_eq!(
            draw(arc(0., 180., 8., true), &[(27, 9), (27, 50), (24, 9)]),
            [true, true, false]
        );
        // As wide as it gets, it is a whole disc that stays inside.
        assert_eq!(
            draw(
                arc(0., 360., 500., false),
                &[(30, 30), (30, 6), (53, 30), (30, 3), (57, 30)]
            ),
            [true, true, true, false, false]
        );
    }

    #[test]
    fn columns_are_painted_as_one_figure() {
        let mut stops = [None; crate::widgets::scene::MAX_STOPS];
        stops[0] = Some((0., Rgba([255, 0, 0, 255])));
        stops[1] = Some((1., Rgba([0, 0, 255, 255])));
        let figure = Figure::Columns {
            area: area(0., 0., 100., 20.),
            columns: vec![area(0., 10., 4., 10.), area(96., 5., 4., 15.)],
            radius: 0.,
            color: Paint::Gradient(Gradient {
                angle: Some(0.),
                stops,
            }),
        };
        let mut easel = Easel::new();
        let canvas = easel.draw((100, 20), 1., &[figure], &[]).unwrap();
        let [left, right] = [(1, 12), (98, 7)].map(|(x, y)| pixel(canvas, x, y));
        assert!(left[2] > 240 && left[0] < 15, "{left:?}");
        assert!(right[0] > 240 && right[2] < 15, "{right:?}");
        for (x, y) in [(1, 8), (98, 3), (50, 15)] {
            assert_eq!(pixel(canvas, x, y), NONE);
        }
    }

    #[test]
    fn flat_lines_end_at_their_last_point() {
        let mut easel = Easel::new();
        let mut draw = |round| {
            let figure = Figure::Path {
                area: Area::default(),
                lines: vec![vec![[10., 10.], [30., 10.]]],
                color: red(),
                width: 4.,
                round,
                fill: None,
            };
            let canvas = easel.draw((40, 20), 1., &[figure], &[]).unwrap();
            [(29, 8), (29, 11), (9, 10), (30, 10), (20, 7), (20, 12)]
                .map(|(x, y)| pixel(canvas, x, y)[3] > 0)
        };
        assert_eq!(draw(false), [true, true, false, false, false, false]);
        assert_eq!(draw(true), [true, true, true, true, false, false]);
    }

    /// The image of `flag` around (20, 20), ten times as large.
    fn turning(file: &Path, pivot: Option<[f32; 2]>, angle: f32) -> Figure {
        Figure::Needle {
            centre: [20., 20.],
            file: file.into(),
            pivot,
            zoom: 10.,
            angle,
        }
    }

    #[test]
    fn image_needles_turn_around_their_pivot() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.png");
        flag(&file);
        let mut easel = Easel::new();
        let mut draw = |scale: f32, pivot, angle, points: [(f32, f32); 4]| {
            let side = (60. * scale) as i32;
            // What comes after is not turned.
            let figures = [turning(&file, pivot, angle), square(50., [0, 0, 255, 255])];
            let canvas = easel.draw((side, side), scale, &figures, &[]).unwrap();
            let at = |v: f32| (v * scale) as i32;
            assert_eq!(pixel(canvas, at(55.), at(5.)), BLUE);
            points.map(|(x, y)| pixel(canvas, at(x), at(y)))
        };
        for scale in [1., 1.5] {
            // From (0, 10) to (40, 30).
            let points = [(3., 13.), (37., 27.), (20., 5.), (20., 35.)];
            assert_eq!(draw(scale, None, 0., points), [RED, BLUE, NONE, NONE]);
            // From (10, 0) to (30, 40), with the left half on top.
            let points = [(13., 3.), (27., 37.), (5., 20.), (35., 20.)];
            assert_eq!(draw(scale, None, 90., points), [RED, BLUE, NONE, NONE]);
            // The top left corner stays: from (0, 20) to (20, 60).
            let points = [(3., 23.), (17., 57.), (23., 23.), (10., 17.)];
            let corner = Some([0., 0.]);
            assert_eq!(draw(scale, corner, 90., points), [RED, BLUE, NONE, NONE]);
        }
    }

    #[test]
    fn images_are_also_read_inside_of_a_look() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.png");
        flag(&file);
        let look = Look {
            shadow: Some(Shadow {
                color: Rgba([0, 255, 0, 255]),
                blur: 0.,
                offset: [0., 5.],
            }),
            ..Look::default()
        };
        let mut easel = Easel::new();
        for figure in [turning(&file, None, 0.), picture(&file, 40., Fit::Contain)] {
            let canvas = easel
                .draw((40, 40), 1., &[styled(figure, look)], &[])
                .unwrap();
            let seen = [(3, 13), (37, 27), (20, 33)].map(|(x, y)| pixel(canvas, x, y));
            assert_eq!(seen, [RED, BLUE, [0, 255, 0, 255]]);
        }
    }

    #[test]
    fn unreadable_needles_show_the_warning_on_their_centre() {
        let mut easel = Easel::new();
        let figures = [turning(Path::new("no-such.png"), Some([9., 9.]), 45.)];
        let canvas = easel.draw((40, 40), 1., &figures, &[]).unwrap();
        let seen = [(4, 20), (35, 20), (20, 4), (20, 20), (3, 20)];
        assert_eq!(
            seen.map(|(x, y)| pixel(canvas, x, y)),
            [WARNING, WARNING, WARNING, NONE, NONE]
        );
        assert!(easel.painter.broken().is_some());
    }

    fn outlined(path: &str, fill: bool, width: f32) -> Figure {
        let outline = Outline::parse(path).unwrap();
        Figure::Outline {
            area: area(0., 0., 40., 40.),
            at: [10., 10.],
            outline: outline.into(),
            fill: fill.then(red),
            stroke: (width > 0.).then(|| (Rgba([0, 0, 255, 255]).into(), width)),
        }
    }

    #[test]
    fn outlines_are_filled_and_stroked() {
        let mut easel = Easel::new();
        let mut draw = |path: &str, fill, width, points: &[(i32, i32)]| -> Vec<_> {
            let figures = [outlined(path, fill, width)];
            let canvas = easel.draw((40, 40), 1., &figures, &[]).unwrap();
            points.iter().map(|&(x, y)| pixel(canvas, x, y)).collect()
        };
        let square = "M0 0h20v20h-20z";
        let points = [(10, 10), (20, 20), (29, 29), (9, 20), (30, 20)];
        assert_eq!(draw(square, true, 0., &points), [RED, RED, RED, NONE, NONE]);
        let points = [(8, 20), (11, 20), (12, 20), (20, 31), (7, 20), (20, 20)];
        assert_eq!(
            draw(square, true, 4., &points),
            [BLUE, BLUE, RED, BLUE, NONE, RED]
        );
        assert_eq!(
            draw(square, false, 2., &[(9, 20), (10, 20), (11, 20), (8, 20)]),
            [BLUE, BLUE, NONE, NONE]
        );
        // One square inside of another, in the same direction: no hole.
        let nested = "M0 0h20v20h-20zm5 5h10v10h-10z";
        assert_eq!(draw(nested, true, 0., &[(20, 20), (12, 12)]), [RED, RED]);
        // Without `M` after closing, and without closing what is filled.
        let two = "M0 0h5v5h-5zl20 20-20 0";
        assert_eq!(
            draw(two, true, 0., &[(13, 11), (12, 27), (25, 28), (27, 13)]),
            [RED, RED, RED, NONE]
        );
        // The middle of each curve is 10 px below its ends.
        for curve in ["M0 0Q10 20 20 0z", "M0 0C0 13.3333 20 13.3333 20 0z"] {
            assert_eq!(
                draw(curve, true, 0., &[(20, 11), (20, 18), (20, 21), (11, 18)]),
                [RED, RED, NONE, NONE],
                "{curve}"
            );
        }
        // Half a disc on each side, depending on the direction.
        let points = [(20, 12), (20, 28), (11, 12)];
        assert_eq!(
            draw("M0 10a10 10 0 0 1 20 0z", true, 0., &points),
            [RED, NONE, NONE]
        );
        assert_eq!(
            draw("M0 10a10 10 0 0 0 20 0z", true, 0., &points),
            [NONE, RED, NONE]
        );
        // An arc that almost comes back to where it began.
        assert_eq!(
            draw(
                "M10 0a10 10 0 1 0 .01 0",
                true,
                0.,
                &[(20, 12), (12, 20), (28, 20)]
            ),
            [RED; 3]
        );
    }

    #[test]
    fn extreme_figures_are_not_an_error() {
        let mut stops = [None; crate::widgets::scene::MAX_STOPS];
        stops[0] = Some((0., Rgba([255, 0, 0, 255])));
        stops[1] = Some((1., Rgba([0, 0, 255, 255])));
        let mut figures: Vec<_> = [
            "M5 5",
            "M5 5z",
            "M5 5zzM6 6",
            "M5 5h0",
            "M-100000 -100000L100000 100000",
            "M-100000 0A100000 100000 0 0 1 100000 0",
            "M0 0A.002 100000 45 1 1 .001 0",
            "M0 0A1e-9 1e-9 0 1 1 20 0",
        ]
        .map(|path| outlined(path, true, 3.))
        .into();
        for angle in [None, Some(0.), Some(90.)] {
            let color = Paint::Gradient(Gradient { angle, stops });
            // A gradient along something without height.
            let mut flat = outlined("M0 0h20", false, 2.);
            if let Figure::Outline { area, stroke, .. } = &mut flat {
                *area = Area { h: 0., ..*area };
                *stroke = Some((color, 2.));
            }
            figures.push(flat);
        }
        for side in [0., 1e-3, 10000.] {
            for sweep in [1e-4, -359.999, 360.] {
                let mut figure = arc(1., sweep, 0.1, true);
                if let Figure::Arc { area, .. } = &mut figure {
                    *area = Area {
                        w: side,
                        h: side,
                        ..*area
                    };
                }
                figures.push(figure);
            }
        }
        let mut easel = Easel::new();
        for figure in figures {
            let drawn = easel.draw((40, 40), 5., slice::from_ref(&figure), &[]);
            assert!(drawn.is_ok(), "{figure:?}");
            easel.surface = easel.painter.surface((1, 1)).unwrap();
        }
    }

    fn styled(figure: Figure, look: Look) -> Figure {
        Figure::Styled {
            figures: vec![figure],
            look,
        }
    }

    #[test]
    fn gradients_span_their_figure() {
        let stops = |list: &[(f32, [u8; 4])]| {
            let mut stops = [None; crate::widgets::scene::MAX_STOPS];
            for (i, (at, color)) in list.iter().enumerate() {
                stops[i] = Some((*at, Rgba(*color)));
            }
            stops
        };
        let red_to_blue = stops(&[(0., [255, 0, 0, 255]), (1., [0, 0, 255, 255])]);
        let mut easel = Easel::new();
        let mut draw = |angle| {
            let fill = Gradient {
                angle,
                stops: red_to_blue,
            };
            let figure = Figure::Box {
                area: area(10., 10., 100., 100.),
                radius: 0.,
                fill: Some(Paint::Gradient(fill)),
                border: None,
                clip: None,
            };
            let canvas = easel.draw((120, 120), 1., &[figure], &[]).unwrap();
            [(12, 60), (107, 60), (60, 12), (60, 60)].map(|(x, y)| pixel(canvas, x, y))
        };
        let near = |a: [u8; 4], b: [u8; 4]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) < 14);
        let right = draw(Some(0.));
        assert!(near(right[0], RED) && near(right[1], BLUE), "{right:?}");
        let down = draw(Some(90.));
        assert!(near(down[2], RED) && down[0] == down[1], "{down:?}");
        let centre = draw(None);
        assert!(near(centre[3], RED) && near(centre[1], BLUE), "{centre:?}");
    }

    #[test]
    fn looks_clip_surround_and_shade_their_figures() {
        let mut easel = Easel::new();
        let mut draw = |look: Look, points: &[(i32, i32)]| {
            let figure = Figure::Box {
                area: area(20., 20., 20., 20.),
                radius: 0.,
                fill: Some(Rgba([255, 0, 0, 255]).into()),
                border: None,
                clip: None,
            };
            let canvas = easel
                .draw((60, 60), 1., &[styled(figure, look)], &[])
                .unwrap();
            let seen: Vec<_> = points.iter().map(|&(x, y)| pixel(canvas, x, y)).collect();
            seen
        };
        let look = Look::default();
        let circle = Look {
            clip: Some((area(20., 20., 20., 20.), 10.)),
            ..look
        };
        assert_eq!(draw(circle, &[(30, 30), (20, 20)]), [RED, NONE]);
        let outline = Look {
            outline: Some((Rgba([0, 0, 255, 255]), 2.)),
            ..look
        };
        let points = [(30, 30), (19, 30), (18, 30), (17, 30), (41, 30), (42, 30)];
        assert_eq!(draw(outline, &points), [RED, BLUE, BLUE, NONE, BLUE, NONE]);
        let shadow = |blur| Look {
            shadow: Some(Shadow {
                color: Rgba([0, 0, 255, 255]),
                blur,
                offset: [5., 0.],
            }),
            ..look
        };
        let points = [(38, 30), (43, 30), (46, 30), (19, 30)];
        assert_eq!(draw(shadow(0.), &points), [RED, BLUE, NONE, NONE]);
        let soft = draw(shadow(6.), &[(38, 30), (45, 30), (51, 30), (56, 30)]);
        assert_eq!(soft[0], RED);
        assert!((80..180).contains(&soft[1][3]), "{soft:?}");
        assert!(soft[2][3] > 0 && soft[3] == NONE, "{soft:?}");
        let blurred = draw(Look { blur: 6., ..look }, &[(30, 30), (20, 30), (15, 30)]);
        assert!((80..180).contains(&blurred[1][3]), "{blurred:?}");
        assert!(blurred[0][2] > 250 && blurred[2][3] > 0, "{blurred:?}");
    }

    /// Repainting the differences has to give the same as painting everything.
    #[test]
    fn partial_repaints_match_complete_ones() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.png");
        flag(&file);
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
            color: Rgba([255, 255, 255, 200]).into(),
            align,
            valign: Align::Start,
            wrap: false,
        };
        let shapes = ["M0 0q20 -15 30 4t-9 20z", "M3 0a12 7 30 1 0 9 4l8 20"]
            .map(|path| std::sync::Arc::new(Outline::parse(path).unwrap()));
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
                    fill: Some(Rgba([10, 20, 30, 150]).into()),
                    border: Some((Rgba([90, 90, 90, 255]).into(), 1.)),
                    clip: None,
                },
                text(12., ["1", "88", "j%Q", "0"][n % 4], 31.3, Align::Start),
                text(140., ["7", "7", "fjf", "fj"][n % 4], 12., Align::End),
                square((n * 37 % 130) as f32 + 0.3, [200, 30, 90, 120]),
                Figure::Path {
                    area: Area::default(),
                    lines: vec![(0..12).map(wave).collect()],
                    color: Rgba([0, 255, 128, 255]).into(),
                    width: 1.7,
                    round: true,
                    fill: Some((Rgba([0, 255, 128, 60]).into(), 90.)),
                },
                square(if n < 6 { 3. } else { 200. }, [1, 2, 3, 255]),
                Figure::Arc {
                    area: area(90.3, 45.2, 40., 47.),
                    start: n as f32 * 31.,
                    sweep: [75., -200., 360.][n % 3],
                    width: [4., 9.5][n % 2],
                    color: Rgba([255, 200, 0, 180]).into(),
                    round: n % 4 < 2,
                },
                Figure::Columns {
                    area: area(5., 50., 40., 40.),
                    columns: (0..5)
                        .map(|i| {
                            let h = ((i * 11 + n * 7) % 40) as f32 + 0.6;
                            area(5. + i as f32 * 8.2, 90. - h, 7.1, h)
                        })
                        .collect(),
                    radius: 2.,
                    color: Rgba([80, 120, 255, 200]).into(),
                },
                Figure::Outline {
                    area: area(0., 0., 60., 60.),
                    at: [60.4 + n as f32 * 1.3, 50.7],
                    outline: shapes[n / 3 % 2].clone(),
                    fill: Some(Rgba([255, 0, 200, 90]).into()),
                    stroke: Some((Rgba([255, 255, 255, 220]).into(), 1. + (n % 4) as f32)),
                },
                Figure::Path {
                    area: Area::default(),
                    lines: vec![vec![[110., 68.], [110. + n as f32 * 1.7, 50.3 + n as f32]]],
                    color: Rgba([255, 80, 80, 255]).into(),
                    width: 5.,
                    round: false,
                    fill: None,
                },
                Figure::Needle {
                    centre: [70.2, 60.1],
                    file: file.clone(),
                    pivot: [None, Some([0.5, 1.5])][n % 2],
                    zoom: 7.3,
                    angle: n as f32 * 33.,
                },
                styled(
                    text(60., ["12", "34", "5j"][n % 3], 24., Align::Start),
                    Look {
                        clip: Some((area(40., 0., 70., 40.), 5.)),
                        blur: if n % 5 == 4 { 3. } else { 0. },
                        outline: Some((Rgba([0, 0, 0, 255]), 1.)),
                        shadow: Some(Shadow {
                            color: Rgba([255, 0, 0, 200]),
                            blur: 5.,
                            offset: [3., -2.],
                        }),
                    },
                ),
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

    fn wall(color: [u8; 3], picture: Option<Source>) -> Arc<Wall> {
        let monitor = Rect::new((0, 0), (400, 200));
        Arc::new(Wall {
            monitor,
            desktop: monitor,
            color: Rgba([color[0], color[1], color[2], 255]),
            picture,
            position: wallpaper::Position::Stretch,
        })
    }

    /// A backdrop of `side` × `side` logical pixels.
    fn backdrop(wall: &Arc<Wall>, origin: [f32; 2], side: f32, frost: f32) -> Figure {
        Figure::Backdrop {
            area: area(0., 0., side, side),
            radius: 0.,
            frost,
            saturation: 1.,
            refract: 0.,
            behind: Behind {
                wall: wall.clone(),
                origin,
            },
        }
    }

    fn glass(wall: &Arc<Wall>, origin: [f32; 2], radius: f32, saturation: f32) -> Figure {
        Figure::Backdrop {
            area: area(0., 0., 20., 20.),
            radius,
            frost: 4.,
            saturation,
            refract: 0.,
            behind: Behind {
                wall: wall.clone(),
                origin,
            },
        }
    }

    #[test]
    fn a_lens_bends_only_its_edge_and_towards_the_middle() {
        let (map, scale) = lens((100, 60), 10., 12.);
        assert_eq!(scale, 12. * BEND * 2.);
        let at = |x: usize, y: usize| {
            let i = (y * 100 + x) * 4;
            [map[i], map[i + 1], map[i + 2], map[i + 3]]
        };
        // Blue is unused, and every pixel is opaque.
        assert!(map.chunks(4).all(|p| p[0] == 128 && p[3] == 255));
        // The middle and anything deeper than the edge stay where they are.
        assert_eq!(at(50, 30), [128, 128, 128, 255]);
        assert_eq!(at(20, 30), [128, 128, 128, 255]);
        // The left side takes from the right, the top from below, and the
        // right side from the left; more at the rim than further in.
        let [_, g, r, _] = at(0, 30);
        assert!(r > 150 && g == 128, "{r} {g}");
        assert!(at(5, 30)[2] < r && at(5, 30)[2] > 128);
        let [_, g, r, _] = at(50, 0);
        assert!(g > 150 && r == 128, "{r} {g}");
        assert!(at(99, 30)[2] < 106);
        // Corners take along their diagonal.
        let [_, g, r, _] = at(1, 1);
        assert!(r > 140 && g > 140, "{r} {g}");
    }

    fn near(a: [u8; 4], b: [u8; 4]) -> bool {
        a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 3)
    }

    #[test]
    fn backdrops_show_their_part_of_the_background() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("fondo.png");
        // Red on the left half and blue on the right one, once stretched.
        flag(&file);
        let wall = wall([0, 0, 0], Some(Source::File(file, None)));
        let mut painter = Easel::new();
        let left = glass(&wall, [40., 90.], 0., 1.);
        let canvas = painter.draw((20, 20), 1., &[left], &[]).unwrap();
        let red = pixel(canvas, 10, 10);
        assert!(near(red, [0, 0, 255, 255]), "{red:?}");
        // Moved over the other half, at twice the scale.
        let right = glass(&wall, [300., 90.], 0., 1.);
        let canvas = painter.draw((40, 40), 2., &[right], &[]).unwrap();
        let blue = pixel(canvas, 20, 20);
        assert!(near(blue, [255, 0, 0, 255]), "{blue:?}");
        // Both come from the same blurred background.
        assert_eq!(painter.painter.frosts.len(), 2);
    }

    #[test]
    fn backdrops_round_their_corners_and_change_the_saturation() {
        let wall = wall([255, 0, 0], None);
        let mut painter = Easel::new();
        let figures = [glass(&wall, [0., 0.], 10., 0.)];
        let canvas = painter.draw((20, 20), 1., &figures, &[]).unwrap();
        assert_eq!(pixel(canvas, 0, 0), [0, 0, 0, 0]);
        // Without saturation, red keeps only its luminance.
        let grey = pixel(canvas, 10, 10);
        assert!(near(grey, [54, 54, 54, 255]), "{grey:?}");
        let figures = [glass(&wall, [0., 0.], 10., 1.)];
        let canvas = painter.draw((20, 20), 1., &figures, &[]).unwrap();
        assert_eq!(pixel(canvas, 10, 10), [0, 0, 255, 255]);
    }

    #[test]
    fn blurred_backgrounds_are_made_once_and_dropped_when_unused() {
        let (red, blue) = (wall([255, 0, 0], None), wall([0, 0, 255], None));
        let mut painter = Easel::new();
        for origin in [[0., 0.], [50., 20.], [0., 0.]] {
            let figures = [glass(&red, origin, 0., 1.)];
            painter.draw((20, 20), 1., &figures, &[]).unwrap();
        }
        assert_eq!(painter.painter.frosts.len(), 1);
        let figures = [glass(&blue, [0., 0.], 0., 1.)];
        painter.draw((20, 20), 1., &figures, &[]).unwrap();
        assert_eq!(painter.painter.frosts.len(), 2);
        // The least used one goes first when there are too many.
        for frost in 1..=FROSTS {
            let figures = [backdrop(&blue, [0., 0.], 20., frost as f32)];
            painter.draw((20, 20), 1., &figures, &[]).unwrap();
        }
        assert_eq!(painter.painter.frosts.len(), FROSTS);
        assert!(painter.painter.frosts.iter().all(|f| f.wall == blue));
        painter.painter.keep(std::slice::from_ref(&red));
        assert!(painter.painter.frosts.is_empty());
    }

    #[test]
    fn the_sample_background_has_spots_of_colour() {
        let mut painter = Easel::new();
        for light in [false, true] {
            let wall = Arc::new(Wall::sample(light));
            let base = wall.color.0;
            let figures = [backdrop(&wall, [940., 520.], 40., 24.)];
            let canvas = painter.draw((40, 40), 1., &figures, &[]).unwrap();
            let [b, g, r, a] = pixel(canvas, 20, 20);
            assert_eq!(a, 255);
            assert_ne!([r, g, b], [base[0], base[1], base[2]], "{light}");
        }
    }
}

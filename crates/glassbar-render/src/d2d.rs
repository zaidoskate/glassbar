use glassbar_core::layout::RectF;
use std::collections::HashMap;
use std::ffi::c_void;
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN,
    D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap, ID2D1DCRenderTarget, ID2D1Factory, ID2D1SolidColorBrush,
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL,
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES, D2D1_DRAW_TEXT_OPTIONS_CLIP,
    D2D1_ELLIPSE, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_RENDER_TARGET_USAGE_GDI_COMPATIBLE, D2D1_ROUNDED_RECT,
    D2D1_SWEEP_DIRECTION_CLOCKWISE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
    DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, AC_SRC_ALPHA,
    AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC,
    HGDIOBJ,
};
use windows::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};

pub struct D2DContext {
    pub d2d_factory: ID2D1Factory,
    pub dwrite_factory: IDWriteFactory,
    pub font_xs: IDWriteTextFormat,
    pub font_small: IDWriteTextFormat,
    pub font_body: IDWriteTextFormat,
    pub font_bold: IDWriteTextFormat,
    pub font_title: IDWriteTextFormat,
    pub font_hero: IDWriteTextFormat,
}

impl D2DContext {
    pub fn new() -> windows::core::Result<Self> {
        unsafe {
            let d2d_factory: ID2D1Factory =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dwrite_factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;

            let font_xs = make_font(&dwrite_factory, 10.5, DWRITE_FONT_WEIGHT_MEDIUM)?;
            let font_small = make_font(&dwrite_factory, 11.5, DWRITE_FONT_WEIGHT_NORMAL)?;
            let font_body = make_font(&dwrite_factory, 12.5, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
            let font_bold = make_font(&dwrite_factory, 13.5, DWRITE_FONT_WEIGHT_BOLD)?;
            let font_title = make_font(&dwrite_factory, 16.5, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
            let font_hero = make_font(&dwrite_factory, 34.0, DWRITE_FONT_WEIGHT_BOLD)?;

            Ok(Self {
                d2d_factory,
                dwrite_factory,
                font_xs,
                font_small,
                font_body,
                font_bold,
                font_title,
                font_hero,
            })
        }
    }

    pub fn create_layered_surface(
        &self,
        hwnd: HWND,
        width: u32,
        height: u32,
    ) -> windows::core::Result<LayeredSurface> {
        let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            usage: D2D1_RENDER_TARGET_USAGE_GDI_COMPATIBLE,
            ..Default::default()
        };
        let target = unsafe { self.d2d_factory.CreateDCRenderTarget(&rt_props)? };
        unsafe {
            target.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }

        let mut surface = LayeredSurface {
            hwnd,
            width: 0,
            height: 0,
            hdc: HDC::default(),
            hbmp: HBITMAP::default(),
            old_obj: HGDIOBJ::default(),
            target,
            factory: self.d2d_factory.clone(),
            icon_cache: HashMap::new(),
        };
        surface.resize(width.max(1), height.max(1));
        Ok(surface)
    }
}

fn make_font(
    factory: &IDWriteFactory,
    size: f32,
    weight: DWRITE_FONT_WEIGHT,
) -> windows::core::Result<IDWriteTextFormat> {
    unsafe {
        let fmt = factory.CreateTextFormat(
            w!("Segoe UI Variable Text"),
            None,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!("en-us"),
        )?;
        let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
        let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
        if let Ok(ellipsis) = factory.CreateEllipsisTrimmingSign(&fmt) {
            let trimming = DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                delimiter: 0,
                delimiterCount: 0,
            };
            let _ = fmt.SetTrimming(&trimming, &ellipsis);
        }
        Ok(fmt)
    }
}

/// Per-pixel alpha Direct2D surface backed by a 32-bit premultiplied BGRA DIB
/// and presented via `UpdateLayeredWindow`. Zero DWM borders, zero rectangular artifacts.
pub struct LayeredSurface {
    pub hwnd: HWND,
    pub width: u32,
    pub height: u32,
    hdc: HDC,
    hbmp: HBITMAP,
    old_obj: HGDIOBJ,
    pub target: ID2D1DCRenderTarget,
    factory: ID2D1Factory,
    icon_cache: HashMap<String, ID2D1Bitmap>,
}

impl LayeredSurface {
    pub fn resize(&mut self, width: u32, height: u32) {
        let w = width.max(1);
        let h = height.max(1);
        if self.width == w && self.height == h && !self.hdc.0.is_null() {
            return;
        }
        self.destroy_dib();

        unsafe {
            let hdc = CreateCompatibleDC(None);
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w as i32,
                    biHeight: -(h as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut c_void = std::ptr::null_mut();
            if let Ok(hbmp) = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
                let old_obj = SelectObject(hdc, hbmp);
                self.hdc = hdc;
                self.hbmp = hbmp;
                self.old_obj = old_obj;
                self.width = w;
                self.height = h;
            } else {
                let _ = DeleteDC(hdc);
            }
        }
    }

    fn destroy_dib(&mut self) {
        unsafe {
            if !self.hdc.0.is_null() {
                if !self.old_obj.0.is_null() {
                    SelectObject(self.hdc, self.old_obj);
                    self.old_obj = HGDIOBJ::default();
                }
                if !self.hbmp.0.is_null() {
                    let _ = DeleteObject(self.hbmp);
                    self.hbmp = HBITMAP::default();
                }
                let _ = DeleteDC(self.hdc);
                self.hdc = HDC::default();
            }
        }
    }

    pub fn begin(&self) {
        if self.hdc.0.is_null() {
            return;
        }
        let rc = RECT {
            left: 0,
            top: 0,
            right: self.width as i32,
            bottom: self.height as i32,
        };
        unsafe {
            let _ = self.target.BindDC(self.hdc, &rc);
            self.target.BeginDraw();
            self.target.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));
        }
    }

    /// Finishes drawing and updates the layered window with per-pixel alpha.
    pub fn present(&self, pos: Option<(i32, i32)>) {
        if self.hdc.0.is_null() {
            return;
        }
        unsafe {
            let _ = self.target.EndDraw(None, None);
            let pt_dst = pos.map(|(x, y)| POINT { x, y });
            let size = SIZE {
                cx: self.width as i32,
                cy: self.height as i32,
            };
            let pt_src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let _ = UpdateLayeredWindow(
                self.hwnd,
                None,
                pt_dst.as_ref().map(|p| p as *const POINT),
                Some(&size),
                self.hdc,
                Some(&pt_src),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
        }
    }

    pub fn brush(&self, r: f32, g: f32, b: f32, a: f32) -> Option<ID2D1SolidColorBrush> {
        unsafe {
            self.target
                .CreateSolidColorBrush(&D2D1_COLOR_F { r, g, b, a }, None)
                .ok()
        }
    }

    pub fn fill_rounded(&self, rect: RectF, radius: f32, color: (f32, f32, f32, f32)) {
        if let Some(brush) = self.brush(color.0, color.1, color.2, color.3) {
            let rr = D2D1_ROUNDED_RECT {
                rect: to_d2d_rect(rect),
                radiusX: radius,
                radiusY: radius,
            };
            unsafe {
                self.target.FillRoundedRectangle(&rr, &brush);
            }
        }
    }

    pub fn stroke_rounded(
        &self,
        rect: RectF,
        radius: f32,
        stroke_width: f32,
        color: (f32, f32, f32, f32),
    ) {
        if let Some(brush) = self.brush(color.0, color.1, color.2, color.3) {
            let rr = D2D1_ROUNDED_RECT {
                rect: to_d2d_rect(rect),
                radiusX: radius,
                radiusY: radius,
            };
            unsafe {
                self.target
                    .DrawRoundedRectangle(&rr, &brush, stroke_width, None);
            }
        }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, r: f32, color: (f32, f32, f32, f32)) {
        if let Some(brush) = self.brush(color.0, color.1, color.2, color.3) {
            let ell = D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy },
                radiusX: r,
                radiusY: r,
            };
            unsafe {
                self.target.FillEllipse(&ell, &brush);
            }
        }
    }

    pub fn stroke_circle(
        &self,
        cx: f32,
        cy: f32,
        r: f32,
        stroke_width: f32,
        color: (f32, f32, f32, f32),
    ) {
        if let Some(brush) = self.brush(color.0, color.1, color.2, color.3) {
            let ell = D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy },
                radiusX: r,
                radiusY: r,
            };
            unsafe {
                self.target.DrawEllipse(&ell, &brush, stroke_width, None);
            }
        }
    }

    /// Draws a smooth clockwise circular progress arc starting at 12 o'clock.
    pub fn stroke_arc(
        &self,
        cx: f32,
        cy: f32,
        radius: f32,
        progress: f32,
        stroke_width: f32,
        color: (f32, f32, f32, f32),
    ) {
        let p = progress.clamp(0.02, 0.999);
        let start_angle = -std::f32::consts::FRAC_PI_2;
        let sweep = p * std::f32::consts::TAU;
        let end_angle = start_angle + sweep;

        let start = D2D_POINT_2F {
            x: cx + radius * start_angle.cos(),
            y: cy + radius * start_angle.sin(),
        };
        let end = D2D_POINT_2F {
            x: cx + radius * end_angle.cos(),
            y: cy + radius * end_angle.sin(),
        };

        let Some(brush) = self.brush(color.0, color.1, color.2, color.3) else {
            return;
        };
        unsafe {
            let Ok(geo) = self.factory.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = geo.Open() else {
                return;
            };
            sink.BeginFigure(start, D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: end,
                size: D2D_SIZE_F {
                    width: radius,
                    height: radius,
                },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: if p > 0.5 {
                    D2D1_ARC_SIZE_LARGE
                } else {
                    D2D1_ARC_SIZE_SMALL
                },
            });
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            if sink.Close().is_ok() {
                self.target.DrawGeometry(&geo, &brush, stroke_width, None);
            }
        }
    }

    pub fn draw_line(
        &self,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        width: f32,
        color: (f32, f32, f32, f32),
    ) {
        if let Some(brush) = self.brush(color.0, color.1, color.2, color.3) {
            unsafe {
                self.target.DrawLine(
                    D2D_POINT_2F { x: x1, y: y1 },
                    D2D_POINT_2F { x: x2, y: y2 },
                    &brush,
                    width,
                    None,
                );
            }
        }
    }

    pub fn draw_text(
        &self,
        text: &str,
        format: &IDWriteTextFormat,
        rect: RectF,
        color: (f32, f32, f32, f32),
        align: TextAlign,
    ) {
        let Some(brush) = self.brush(color.0, color.1, color.2, color.3) else {
            return;
        };
        let wide: Vec<u16> = text.encode_utf16().collect();
        let d2d_rect = to_d2d_rect(rect);
        let dwrite_align: DWRITE_TEXT_ALIGNMENT = match align {
            TextAlign::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
            TextAlign::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
            TextAlign::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
        };
        unsafe {
            let _ = format.SetTextAlignment(dwrite_align);
            self.target.DrawText(
                &wide,
                format,
                &d2d_rect,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    /// Uploads or retrieves a cached premultiplied BGRA app icon bitmap and draws it.
    pub fn draw_cached_icon(
        &mut self,
        key: &str,
        bgra_provider: impl FnOnce() -> Option<(u32, u32, Vec<u8>)>,
        dest: RectF,
        opacity: f32,
    ) -> bool {
        if !self.icon_cache.contains_key(key) {
            if let Some((w, h, pixels)) = bgra_provider() {
                let props = D2D1_BITMAP_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    dpiX: 96.0,
                    dpiY: 96.0,
                };
                unsafe {
                    if let Ok(bmp) = self.target.CreateBitmap(
                        D2D_SIZE_U {
                            width: w,
                            height: h,
                        },
                        Some(pixels.as_ptr().cast::<c_void>()),
                        w * 4,
                        &props,
                    ) {
                        self.icon_cache.insert(key.to_string(), bmp);
                    }
                }
            }
        }

        if let Some(bmp) = self.icon_cache.get(key) {
            let d2d_dest = to_d2d_rect(dest);
            unsafe {
                self.target.DrawBitmap(
                    bmp,
                    Some(&d2d_dest),
                    opacity,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
            }
            true
        } else {
            false
        }
    }

    /// Smooth, borderless dark-glass pill with a hairline inner highlight (no ugly outer border).
    pub fn draw_glass_pill(&self, rect: RectF, radius: f32, bg_alpha: f32) {
        self.fill_rounded(rect, radius, (0.075, 0.082, 0.105, bg_alpha));
        self.stroke_rounded(
            RectF::new(rect.x + 0.5, rect.y + 0.5, rect.w - 1.0, rect.h - 1.0),
            radius,
            0.8,
            (1.0, 1.0, 1.0, 0.09),
        );
    }
}

impl Drop for LayeredSurface {
    fn drop(&mut self) {
        self.destroy_dib();
    }
}

#[derive(Debug, Clone, Copy)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

pub fn to_d2d_rect(r: RectF) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.x,
        top: r.y,
        right: r.right(),
        bottom: r.bottom(),
    }
}

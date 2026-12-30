use glassbar_core::layout::RectF;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F,
    D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, ID2D1HwndRenderTarget, ID2D1SolidColorBrush,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_HWND_RENDER_TARGET_PROPERTIES,
    D2D1_PRESENT_OPTIONS_NONE, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT,
    D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

pub struct D2DContext {
    pub d2d_factory: ID2D1Factory,
    pub dwrite_factory: IDWriteFactory,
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

            let font_small = make_font(&dwrite_factory, 11.0, DWRITE_FONT_WEIGHT_NORMAL)?;
            let font_body = make_font(&dwrite_factory, 12.5, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
            let font_bold = make_font(&dwrite_factory, 13.5, DWRITE_FONT_WEIGHT_BOLD)?;
            let font_title = make_font(&dwrite_factory, 17.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?;
            let font_hero = make_font(&dwrite_factory, 34.0, DWRITE_FONT_WEIGHT_BOLD)?;

            Ok(Self {
                d2d_factory,
                dwrite_factory,
                font_small,
                font_body,
                font_bold,
                font_title,
                font_hero,
            })
        }
    }

    pub fn create_surface(
        &self,
        hwnd: HWND,
        width: u32,
        height: u32,
    ) -> windows::core::Result<RenderSurface> {
        let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
            hwnd,
            pixelSize: D2D_SIZE_U {
                width: width.max(1),
                height: height.max(1),
            },
            presentOptions: D2D1_PRESENT_OPTIONS_NONE,
        };
        let target = unsafe {
            self.d2d_factory
                .CreateHwndRenderTarget(&rt_props, &hwnd_props)?
        };
        Ok(RenderSurface { target })
    }
}

fn make_font(
    factory: &IDWriteFactory,
    size: f32,
    weight: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT,
) -> windows::core::Result<IDWriteTextFormat> {
    unsafe {
        let fmt = factory.CreateTextFormat(
            w!("Segoe UI"),
            None,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!("en-us"),
        )?;
        let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
        let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
        Ok(fmt)
    }
}

pub struct RenderSurface {
    pub target: ID2D1HwndRenderTarget,
}

impl RenderSurface {
    pub fn resize(&self, width: u32, height: u32) {
        let size = D2D_SIZE_U {
            width: width.max(1),
            height: height.max(1),
        };
        unsafe {
            let _ = self.target.Resize(&size);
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
                windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_CLIP,
                windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    pub fn draw_glass_card(&self, rect: RectF, radius: f32, bg_alpha: f32) {
        // Frosted dark-glass body
        self.fill_rounded(rect, radius, (0.09, 0.10, 0.13, bg_alpha));
        // Subtle 1px rim highlight
        self.stroke_rounded(
            RectF::new(rect.x + 0.5, rect.y + 0.5, rect.w - 1.0, rect.h - 1.0),
            radius,
            1.0,
            (1.0, 1.0, 1.0, 0.14),
        );
    }

    pub fn clear_transparent(&self) {
        unsafe {
            self.target.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));
        }
    }

    pub fn begin(&self) {
        unsafe {
            self.target.BeginDraw();
        }
    }

    /// Returns `true` if the render target needs to be recreated (device lost).
    pub fn end(&self) -> bool {
        unsafe { self.target.EndDraw(None, None).is_err() }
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

pub fn empty_pcwstr() -> PCWSTR {
    PCWSTR::null()
}

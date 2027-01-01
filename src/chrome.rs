//! Native chrome uses device-independent coordinates. Drawing and hit testing
//! share the same geometry, including the visible range of a crowded tab strip.
use crate::app::{Action, App, icon};
use crate::lifecycle::State;
use windows::{
    Win32::{
        Foundation::{HWND, RECT},
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Imaging::*,
        },
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
        UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::GetClientRect},
    },
    core::{Result, w},
};

const INK: u32 = 0x402117;
const BRAND: u32 = 0x9d3512;
const FAINT: u32 = 0x8c7770;
const LINE: u32 = 0xe7dcd4;
const HOVER: u32 = 0xefe1d6;
const WHITE: u32 = 0xffffff;
const TOP: f32 = 96.;

fn rgb(c: u32) -> D2D1_COLOR_F {
    let ch = |shift: u32| ((c >> shift) & 255) as f32 / 255.;
    D2D1_COLOR_F {
        r: ch(16),
        g: ch(8),
        b: ch(0),
        a: 1.,
    }
}

type Rect = D2D_RECT_F;
fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
fn contains(r: Rect, x: f32, y: f32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

pub struct Layout {
    pub width: f32,
    height: f32,
    scale: f32,
    size: D2D_SIZE_U,
}

struct Strip {
    first: usize,
    count: usize,
    step: f32,
}
impl Strip {
    fn new(width: f32, tabs: usize, active: usize) -> Self {
        let available = width - 64.;
        let count = tabs.min(((available / 80.) as usize).max(1));
        let step = (available / count as f32).min(220.);
        let first = active.saturating_sub(count / 2).min(tabs - count);
        Self { first, count, step }
    }
    fn tab(&self, slot: usize) -> Rect {
        rect(10. + self.step * slot as f32, 6., self.step - 3., 34.)
    }
    fn close(&self, slot: usize) -> Rect {
        rect(self.tab(slot).right - 25., 10., 22., 25.)
    }
    fn caption(&self, slot: usize) -> Rect {
        let left = self.tab(slot).left + if self.step >= 124. { 33. } else { 6. };
        rect(left, 6., self.close(slot).left - left, 33.)
    }
    fn plus(&self) -> Rect {
        rect(14. + self.step * self.count as f32, 7., 32., 32.)
    }
}

impl Layout {
    pub fn new(hwnd: HWND) -> Result<Self> {
        unsafe {
            let mut r = RECT::default();
            GetClientRect(hwnd, &mut r)?;
            let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.;
            Ok(Self {
                width: r.right as f32 / scale,
                height: r.bottom as f32 / scale,
                scale,
                size: D2D_SIZE_U {
                    width: r.right.max(1) as u32,
                    height: r.bottom.max(1) as u32,
                },
            })
        }
    }
    pub fn px(&self, dip: f32) -> i32 {
        (dip * self.scale).round() as i32
    }
    pub fn page(&self) -> RECT {
        RECT {
            left: 0,
            top: self.px(TOP),
            right: self.size.width as i32,
            bottom: self.size.height as i32,
        }
    }
    fn memory(&self) -> Rect {
        rect(self.width - 136., 54., 92., 31.)
    }
    fn tools(&self) -> Rect {
        rect(self.width - 39., 54., 31., 31.)
    }
    fn recover(&self) -> Rect {
        rect(self.width / 2. - 143., self.center() + 85., 286., 33.)
    }
    pub fn star(&self) -> Rect {
        rect(self.address().right - 34., 54., 30., 30.)
    }
    fn address(&self) -> Rect {
        rect(120., 51., self.width - 266., 37.)
    }
    fn center(&self) -> f32 {
        TOP + (self.height - TOP) * 0.45
    }
    fn start(&self) -> Rect {
        let w = 472f32.min(self.width - 42.);
        rect((self.width - w) / 2., self.center() + 23., w, 54.)
    }

    fn controls(&self, app: &App) -> [(Rect, Action, &'static str, bool); 3] {
        let t = &app.tabs[app.active];
        let stop = t.loading && t.page.is_some();
        [
            (rect(9., 53., 33., 33.), Action::Back, "\u{e72b}", t.back),
            (
                rect(45., 53., 33., 33.),
                Action::Forward,
                "\u{e72a}",
                t.forward,
            ),
            (
                rect(81., 53., 33., 33.),
                if stop { Action::Stop } else { Action::Reload },
                if stop { "\u{e711}" } else { "\u{e72c}" },
                t.page.is_some() || t.error.is_some(),
            ),
        ]
    }

    pub fn hit(&self, app: &App, x: i32, y: i32) -> Option<Action> {
        let (x, y) = (x as f32 / self.scale, y as f32 / self.scale);
        let strip = Strip::new(self.width, app.tabs.len(), app.active);
        for k in 0..strip.count {
            let i = strip.first + k;
            if contains(strip.close(k), x, y) {
                return Some(Action::Close(i));
            }
            if contains(strip.tab(k), x, y) {
                return Some(Action::Select(i));
            }
        }
        if contains(strip.plus(), x, y) {
            return Some(Action::New);
        }
        for (rect, cmd, _, enabled) in self.controls(app) {
            if enabled && contains(rect, x, y) {
                return Some(cmd);
            }
        }
        if contains(self.tools(), x, y) {
            return Some(Action::Tools);
        }
        if app.pending().is_some()
            && app.tabs[app.active].url.is_empty()
            && contains(self.recover(), x, y)
        {
            return Some(Action::Recover);
        }
        if !app.private && contains(self.star(), x, y) {
            return Some(Action::Bookmarks);
        }
        if contains(self.memory(), x, y) {
            return Some(Action::Options);
        }
        let t = &app.tabs[app.active];
        if contains(self.address(), x, y) || (t.url.is_empty() && contains(self.start(), x, y)) {
            return Some(Action::Address);
        }
        None
    }
}

pub struct Canvas {
    target: ID2D1HwndRenderTarget,
    brush: ID2D1SolidColorBrush,
    logo: ID2D1Bitmap,
    label: IDWriteTextFormat,
    center: IDWriteTextFormat,
    glyph: IDWriteTextFormat,
    brand: IDWriteTextFormat,
    regular: IDWriteTextFormat,
}

impl Canvas {
    pub fn new(app: &App) -> Result<Self> {
        unsafe {
            let l = &app.layout;
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let target = d2d.CreateHwndRenderTarget(
                &D2D1_RENDER_TARGET_PROPERTIES {
                    dpiX: 96. * l.scale,
                    dpiY: 96. * l.scale,
                    ..Default::default()
                },
                &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                    hwnd: app.hwnd,
                    pixelSize: l.size,
                    ..Default::default()
                },
            )?;
            let brush = target.CreateSolidColorBrush(&rgb(INK), None)?;
            let wic: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let bitmap = wic.CreateBitmapFromHICON(icon(128)?)?;
            // HICON may be straight-alpha BGRA. Direct2D needs premultiplied pixels.
            let pixels = wic.CreateFormatConverter()?;
            pixels.Initialize(
                &bitmap,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.,
                WICBitmapPaletteTypeCustom,
            )?;
            let logo = target.CreateBitmapFromWicBitmap(&pixels, None)?;
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let format = |family, size, bold, center| -> Result<IDWriteTextFormat> {
                let weight = if bold {
                    DWRITE_FONT_WEIGHT_SEMI_BOLD
                } else {
                    DWRITE_FONT_WEIGHT_NORMAL
                };
                let f = dw.CreateTextFormat(
                    family,
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!("en-US"),
                )?;
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                if center {
                    f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
                }
                Ok(f)
            };
            let ui = w!("Segoe UI");
            Ok(Self {
                target,
                brush,
                logo,
                label: format(ui, 13., false, false)?,
                center: format(ui, 13., true, true)?,
                glyph: format(w!("Segoe MDL2 Assets"), 14., false, true)?,
                brand: format(ui, 42., true, false)?,
                regular: format(ui, 15., false, false)?,
            })
        }
    }

    fn fill(&self, r: Rect, rad: f32, color: u32) {
        unsafe {
            self.brush.SetColor(&rgb(color));
            self.target.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: r,
                    radiusX: rad,
                    radiusY: rad,
                },
                &self.brush,
            );
        }
    }
    fn text(&self, s: &str, r: Rect, font: &IDWriteTextFormat, color: u32) {
        unsafe {
            self.brush.SetColor(&rgb(color));
            let utf: Vec<_> = s.encode_utf16().collect();
            self.target.DrawText(
                &utf,
                font,
                &r,
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }
    fn bitmap(&self, r: Rect) {
        unsafe {
            self.target.DrawBitmap(
                &self.logo,
                Some(&r),
                1.,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
    }
    pub fn draw(&self, app: &App) -> Result<()> {
        let l = &app.layout;
        let w = l.width;
        let selected = &app.tabs[app.active];
        let strip = Strip::new(w, app.tabs.len(), app.active);
        unsafe {
            self.target.BeginDraw();
            self.target.Clear(Some(&rgb(0xfffbf6)));
        }
        self.fill(
            rect(0., 0., w, 46.),
            0.,
            if app.private { 0xe6e1f8 } else { 0xf0e6dd },
        );
        self.fill(rect(0., 45., w, TOP - 45.), 0., WHITE);
        self.fill(rect(0., TOP - 1., w, 1.), 0., LINE);
        for k in 0..strip.count {
            let i = strip.first + k;
            let t = &app.tabs[i];
            let b = strip.tab(k);
            let close = strip.close(k);
            if i == app.active {
                self.fill(b, 8., WHITE);
            } else if app.hover == Some(Action::Select(i)) {
                self.fill(b, 8., 0xfaf4ee);
            }
            let mut caption = strip.caption(k);
            if matches!(t.state, State::Lazy | State::Suspended | State::Unloaded(_)) {
                let x = b.left + if strip.step >= 124. { 12. } else { 6. };
                if t.state == State::Suspended {
                    self.fill(rect(x, 18., 3., 10.), 1., BRAND);
                    self.fill(rect(x + 5., 18., 3., 10.), 1., BRAND);
                } else if matches!(t.state, State::Unloaded(_)) {
                    self.fill(rect(x, 26., 11., 2.), 1., BRAND);
                    self.fill(rect(x + 4.5, 16., 2., 8.), 1., BRAND);
                    for j in 0..3 {
                        let d = j as f32;
                        self.fill(rect(x + 1.5 + d, 20. + d, 2., 2.), 1., BRAND);
                        self.fill(rect(x + 7.5 - d, 20. + d, 2., 2.), 1., BRAND);
                    }
                } else {
                    self.fill(rect(x, 18., 10., 10.), 5., FAINT);
                    self.fill(rect(x + 2., 20., 6., 6.), 3., 0xf0e6dd);
                }
                caption.left = caption.left.max(x + 15.);
            } else if strip.step >= 124. {
                if t.url.is_empty() {
                    self.bitmap(rect(b.left + 10., 15., 16., 16.));
                } else {
                    self.fill(
                        rect(b.left + 13., 19., 8., 8.),
                        4.,
                        if t.loading {
                            0xd8904d
                        } else if i == app.active {
                            BRAND
                        } else {
                            FAINT
                        },
                    );
                }
            }
            if t.protected || t.site_protected {
                self.fill(
                    rect(b.left + 10., 36., b.right - b.left - 20., 2.),
                    1.,
                    BRAND,
                );
            }
            let color = if matches!(t.state, State::Lazy | State::Unloaded(_)) {
                FAINT
            } else {
                INK
            };
            self.text(t.caption(), caption, &self.label, color);
            if app.hover == Some(Action::Close(i)) {
                self.fill(close, 6., HOVER);
            }
            self.text("×", close, &self.center, INK);
        }
        if app.hover == Some(Action::New) {
            self.fill(strip.plus(), 7., WHITE);
        }
        self.text("\u{e710}", strip.plus(), &self.glyph, INK);
        for (r, cmd, icon, enabled) in l.controls(app) {
            if enabled && app.hover == Some(cmd) {
                self.fill(r, 8., HOVER);
            }
            self.text(icon, r, &self.glyph, if enabled { INK } else { 0xbbaea5 });
        }
        let field = l.address();
        self.fill(field, 12., LINE);
        self.fill(
            rect(
                field.left + 1.,
                field.top + 1.,
                field.right - field.left - 2.,
                35.,
            ),
            11.,
            WHITE,
        );
        self.text("\u{e721}", rect(123., 52., 30., 35.), &self.glyph, FAINT);
        let star = l.star();
        if app.private {
            self.fill(star, 8., 0xf1edff);
            self.text("\u{e72e}", star, &self.glyph, 0x5c4695);
        } else {
            if app.hover == Some(Action::Bookmarks) {
                self.fill(star, 8., HOVER);
            }
            let saved = app.bookmarks.iter().any(|b| b.url == selected.url);
            self.text(
                if saved { "\u{e735}" } else { "\u{e734}" },
                star,
                &self.glyph,
                if saved { BRAND } else { FAINT },
            );
        }
        let menu = l.tools();
        if app.hover == Some(Action::Tools) {
            self.fill(menu, 8., HOVER);
        }
        self.text("\u{e712}", menu, &self.glyph, INK);
        let chip = l.memory();
        self.fill(
            chip,
            10.,
            if app.hover == Some(Action::Options) {
                HOVER
            } else {
                0xfcf1e7
            },
        );
        let reading = app
            .reading
            .replace(" MiB RAM", " MiB")
            .replace(" MiB commit", " MiB C")
            .replace("RAM unavailable", "RAM —");
        self.text(&reading, chip, &self.center, BRAND);
        if selected.page.is_none() {
            let x = w / 2.;
            let y = l.center();
            self.bitmap(rect(x - 111., y - 72., 66., 66.));
            self.text(
                "TeaTab",
                rect(x - 27., y - 77., 166., 71.),
                &self.brand,
                INK,
            );
            if selected.url.is_empty() {
                let r = l.start();
                if let Some(saved) = app.pending() {
                    let button = l.recover();
                    self.fill(
                        button,
                        9.,
                        if app.hover == Some(Action::Recover) {
                            INK
                        } else {
                            BRAND
                        },
                    );
                    self.text(
                        &format!(
                            "{}   ·   {} tabs",
                            if saved.clean {
                                "Reopen session"
                            } else {
                                "Recover after crash"
                            },
                            saved.tabs.len()
                        ),
                        button,
                        &self.center,
                        WHITE,
                    );
                } else if app.private {
                    self.text(
                        "Private window   ·   Downloads stay on this PC",
                        rect(x - 208., y + 83., 416., 32.),
                        &self.center,
                        0x5c4695,
                    );
                }
                self.fill(
                    r,
                    17.,
                    if app.hover == Some(Action::Address) {
                        BRAND
                    } else {
                        LINE
                    },
                );
                self.fill(
                    rect(r.left + 1., r.top + 1., r.right - r.left - 2., 52.),
                    16.,
                    WHITE,
                );
                self.text(
                    "\u{e721}",
                    rect(r.left + 10., r.top, 37., 54.),
                    &self.glyph,
                    BRAND,
                );
                self.text(
                    "Search Google or type an address",
                    rect(r.left + 49., r.top, 290., 54.),
                    &self.regular,
                    INK,
                );
                self.fill(rect(r.right - 79., r.top + 13., 65., 28.), 7., 0xf8f1eb);
                self.text(
                    "Ctrl + L",
                    rect(r.right - 79., r.top + 13., 65., 28.),
                    &self.center,
                    BRAND,
                );
            } else {
                let message = selected
                    .error
                    .as_deref()
                    .unwrap_or(if selected.restoring() {
                        "Restoring tab…"
                    } else {
                        "Opening page…"
                    });
                self.text(message, rect(5., y + 18., w - 10., 42.), &self.center, INK);
            }
        }
        unsafe { self.target.EndDraw(None, None) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bookmark_target_stays_between_the_editor_and_ram_button() {
        for width in [540., 984., 1920.] {
            for scale in [1., 1.25, 1.5, 2.] {
                let layout = Layout {
                    width,
                    height: 600.,
                    scale,
                    size: D2D_SIZE_U::default(),
                };
                let star = layout.star();
                assert!(star.left - 159. > 170.);
                assert!(star.right < layout.memory().left);
                assert!(contains(star, width - 165., 69.));
                assert!(star.left > layout.address().left);
                assert!(star.right < layout.address().right);
            }
        }
    }

    #[test]
    fn ten_tabs_have_room_for_numbered_titles() {
        let strip = Strip::new(976., 10, 9);
        let caption = strip.caption(9);
        assert!(caption.right - caption.left >= 56.);
        assert!(caption.right <= strip.close(9).left);
    }

    #[test]
    fn overflowing_tabs_allow_mouse_traversal_in_both_directions() {
        let strip = Strip::new(540., 10, 6);
        assert!(strip.first < 6);
        assert!(strip.first + strip.count > 7);
    }

    #[test]
    fn tab_controls_fit_and_selected_tab_stays_visible() {
        for width in [540., 780., 1184., 1920.] {
            for n in [1, 5, 10, 100] {
                for i in 0..n {
                    let s = Strip::new(width, n, i);
                    assert!((s.first..s.first + s.count).contains(&i));
                    assert!(s.plus().right <= width);
                    assert!(s.close(0).left > s.tab(0).left + 24.);
                }
            }
        }
    }
}

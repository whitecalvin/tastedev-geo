//! Map printing: `POST /rest/print` lays out one page (A4 or A3, portrait or landscape) with a
//! title, the map at a chosen or fitted scale, a legend, a scale bar and a north arrow, and answers
//! with a PDF (or a PNG of the same page).
//!
//! The map and legend images come from this server's WMS, requested with the caller's own headers,
//! so layer grants and data rules apply. The page is drawn as one image and placed in a minimal
//! PDF; text uses a system font with Korean glyphs when one is found (`TASTEGEO_PRINT_FONT` names
//! one), otherwise a built-in bitmap font that has only Latin letters.

use std::fmt::Write as _;
use std::io::Write as _;
use std::sync::OnceLock;

use ab_glyph::{Font as _, FontVec, PxScale, ScaleFont as _, point};
use axum::Extension;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use tastegeo_security::Action;

use super::{
    AppState, ResolvedClientIp, authorize_rest_collection, dispatch_ows, emit_rest_success,
    rest_denial,
};

const MM_PER_INCH: f64 = 25.4;
const MARGIN_MM: f64 = 10.0;
const TITLE_MM: f64 = 12.0;
const COMMENT_MM: f64 = 6.0;
const FOOTER_MM: f64 = 11.0;
const LEGEND_MM: f64 = 50.0;
const GAP_MM: f64 = 3.0;
/// Largest map image side the WMS renders by default.
const MAX_MAP_PIXELS: f64 = 4096.0;
/// Metres in one degree along the equator (WGS 84).
const METRES_PER_DEGREE: f64 = 111_319.490_793_273_57;

#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
pub(crate) enum Paper {
    #[default]
    A4,
    A3,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Orientation {
    #[default]
    Portrait,
    Landscape,
}

const fn yes() -> bool {
    true
}

fn default_crs() -> String {
    "EPSG:3857".to_owned()
}

/// What to print.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PrintRequest {
    pub layers: Vec<String>,
    #[serde(default)]
    pub styles: Vec<String>,
    /// The area to show (`minx, miny, maxx, maxy` in `crs`); with `scale` only its centre counts.
    pub bbox: [f64; 4],
    #[serde(default = "default_crs")]
    pub crs: String,
    /// The scale denominator (`25000` for 1:25,000); without it the area is fitted to the page.
    #[serde(default)]
    pub scale: Option<f64>,
    #[serde(default)]
    pub paper: Paper,
    #[serde(default)]
    pub orientation: Orientation,
    #[serde(default)]
    pub dpi: Option<u32>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub comment: Option<String>,
    #[serde(default = "yes")]
    pub legend: bool,
    #[serde(default = "yes")]
    pub scale_bar: bool,
    #[serde(default = "yes")]
    pub north_arrow: bool,
    /// The legend heading (default `Legend`).
    #[serde(default)]
    pub legend_title: Option<String>,
    /// A `TIME` value for layers with a time dimension.
    #[serde(default)]
    pub time: Option<String>,
    /// `pdf` (default) or `png`.
    #[serde(default)]
    pub format: Option<String>,
}

/// A rectangle on the page, in millimetres from the top left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Where each part goes on the page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Layout {
    pub page_width: f64,
    pub page_height: f64,
    pub title: Option<Area>,
    pub map: Area,
    pub legend: Option<Area>,
    pub footer: Area,
}

/// The paper size in millimetres (width, height).
pub(crate) const fn paper_mm(paper: Paper, orientation: Orientation) -> (f64, f64) {
    let (short, long) = match paper {
        Paper::A4 => (210.0, 297.0),
        Paper::A3 => (297.0, 420.0),
    };
    match orientation {
        Orientation::Portrait => (short, long),
        Orientation::Landscape => (long, short),
    }
}

pub(crate) fn layout(request: &PrintRequest) -> Layout {
    let (page_width, page_height) = paper_mm(request.paper, request.orientation);
    let mut top = MARGIN_MM;
    let title = request
        .title
        .as_deref()
        .filter(|title| !title.trim().is_empty())
        .map(|_| {
            let height = TITLE_MM
                + if request
                    .comment
                    .as_deref()
                    .is_some_and(|comment| !comment.trim().is_empty())
                {
                    COMMENT_MM
                } else {
                    0.0
                };
            let area = Area {
                x: MARGIN_MM,
                y: top,
                width: page_width - 2.0 * MARGIN_MM,
                height,
            };
            top += height + GAP_MM;
            area
        });
    let footer = Area {
        x: MARGIN_MM,
        y: page_height - MARGIN_MM - FOOTER_MM,
        width: page_width - 2.0 * MARGIN_MM,
        height: FOOTER_MM,
    };
    let body_height = footer.y - GAP_MM - top;
    let full_width = page_width - 2.0 * MARGIN_MM;
    let legend = request.legend.then_some(Area {
        x: page_width - MARGIN_MM - LEGEND_MM,
        y: top,
        width: LEGEND_MM,
        height: body_height,
    });
    let map = Area {
        x: MARGIN_MM,
        y: top,
        width: if legend.is_some() {
            full_width - LEGEND_MM - GAP_MM
        } else {
            full_width
        },
        height: body_height,
    };
    Layout {
        page_width,
        page_height,
        title,
        map,
        legend,
        footer,
    }
}

/// The map extent, scale and resolution worked out for a frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct MapExtent {
    pub bbox: [f64; 4],
    pub scale: f64,
}

/// Metres per CRS unit along x and y at the area's centre (degrees shrink with latitude).
fn metres_per_unit(crs: tastegeo_crs::CrsId, centre_y: f64) -> (f64, f64) {
    match crs.coordinate_unit() {
        Some(tastegeo_crs::CoordinateUnit::Degree) => (
            METRES_PER_DEGREE * centre_y.to_radians().cos().max(0.01),
            METRES_PER_DEGREE,
        ),
        _ => (1.0, 1.0),
    }
}

/// The bbox for a frame: the requested area at `scale`, or the area widened to the frame's shape.
pub(crate) fn map_extent(
    bbox: [f64; 4],
    crs: tastegeo_crs::CrsId,
    scale: Option<f64>,
    frame_mm: (f64, f64),
) -> MapExtent {
    let centre = (
        f64::midpoint(bbox[0], bbox[2]),
        f64::midpoint(bbox[1], bbox[3]),
    );
    let (unit_x, unit_y) = metres_per_unit(crs, centre.1);
    let frame_metres = (frame_mm.0 / 1000.0, frame_mm.1 / 1000.0);
    let scale = scale.unwrap_or_else(|| {
        let ground = ((bbox[2] - bbox[0]) * unit_x, (bbox[3] - bbox[1]) * unit_y);
        (ground.0 / frame_metres.0).max(ground.1 / frame_metres.1)
    });
    let half = (
        frame_metres.0 * scale / unit_x / 2.0,
        frame_metres.1 * scale / unit_y / 2.0,
    );
    MapExtent {
        bbox: [
            centre.0 - half.0,
            centre.1 - half.1,
            centre.0 + half.0,
            centre.1 + half.1,
        ],
        scale,
    }
}

/// A round scale bar length (1, 2 or 5 × 10ⁿ metres) near `target` metres.
pub(crate) fn scale_bar_metres(target: f64) -> f64 {
    let power = 10f64.powf(target.log10().floor());
    [5.0, 2.0, 1.0]
        .into_iter()
        .map(|step| step * power)
        .find(|length| *length <= target)
        .unwrap_or(power)
}

fn distance_label(metres: f64) -> String {
    if metres >= 1000.0 {
        format!("{} km", trim_number(metres / 1000.0))
    } else {
        format!("{} m", trim_number(metres))
    }
}

fn trim_number(value: f64) -> String {
    let text = format!("{value:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// `25000` → `1:25,000`.
pub(crate) fn scale_label(scale: f64) -> String {
    let digits = format!("{:.0}", scale.round());
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    format!("1:{grouped}")
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 256
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | ':' | '-'))
}

/// Checks the request; the reason when it is refused.
pub(crate) fn validate(request: &PrintRequest) -> Result<tastegeo_crs::CrsId, &'static str> {
    if request.layers.is_empty()
        || request.layers.len() > 32
        || !request.layers.iter().all(|layer| valid_name(layer))
    {
        return Err("layers: 1 to 32 layer names");
    }
    if request.styles.len() > request.layers.len()
        || !request
            .styles
            .iter()
            .all(|style| style.is_empty() || valid_name(style))
    {
        return Err("styles: at most one per layer");
    }
    let [min_x, min_y, max_x, max_y] = request.bbox;
    if !request.bbox.iter().all(|value| value.is_finite()) || min_x >= max_x || min_y >= max_y {
        return Err("bbox: minx, miny, maxx, maxy with min below max");
    }
    let crs = request
        .crs
        .parse::<tastegeo_crs::CrsId>()
        .map_err(|_| "crs: an EPSG code")?;
    if request
        .scale
        .is_some_and(|scale| !(100.0..=100_000_000.0).contains(&scale))
    {
        return Err("scale: 100 to 100000000");
    }
    if request.dpi.is_some_and(|dpi| !(72..=300).contains(&dpi)) {
        return Err("dpi: 72 to 300");
    }
    if request
        .title
        .as_ref()
        .is_some_and(|title| title.chars().count() > 120)
        || request
            .comment
            .as_ref()
            .is_some_and(|comment| comment.chars().count() > 300)
        || request
            .legend_title
            .as_ref()
            .is_some_and(|title| title.chars().count() > 40)
    {
        return Err("title: at most 120 characters, comment 300, legend title 40");
    }
    if request
        .time
        .as_ref()
        .is_some_and(|time| time.len() > 128 || time.chars().any(char::is_control))
    {
        return Err("time: a short TIME value");
    }
    if !matches!(request.format.as_deref(), None | Some("pdf" | "png")) {
        return Err("format: pdf or png");
    }
    Ok(crs)
}

// ── Drawing ──────────────────────────────────────────────────────────────────────────────────────

/// An RGB page.
pub(crate) struct Canvas {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Canvas {
    fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pixels: vec![255; width as usize * height as usize * 3],
        }
    }

    fn blend(&mut self, x: i64, y: i64, color: [u8; 3], alpha: f32) {
        if x < 0
            || y < 0
            || x >= i64::from(self.width)
            || y >= i64::from(self.height)
            || alpha <= 0.0
        {
            return;
        }
        let index = (usize::try_from(y).unwrap_or(0) * self.width as usize
            + usize::try_from(x).unwrap_or(0))
            * 3;
        let alpha = alpha.min(1.0);
        for (channel, value) in color.iter().enumerate() {
            let old = f32::from(self.pixels[index + channel]);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let mixed = (old + (f32::from(*value) - old) * alpha).round() as u8;
            self.pixels[index + channel] = mixed;
        }
    }

    fn fill(&mut self, x: f64, y: f64, width: f64, height: f64, color: [u8; 3]) {
        #[allow(clippy::cast_possible_truncation)]
        let (left, top, right, bottom) = (
            x.round() as i64,
            y.round() as i64,
            (x + width).round() as i64,
            (y + height).round() as i64,
        );
        for row in top..bottom {
            for column in left..right {
                self.blend(column, row, color, 1.0);
            }
        }
    }

    fn stroke(&mut self, x: f64, y: f64, width: f64, height: f64, line: f64, color: [u8; 3]) {
        self.fill(x, y, width, line, color);
        self.fill(x, y + height - line, width, line, color);
        self.fill(x, y, line, height, color);
        self.fill(x + width - line, y, line, height, color);
    }

    /// Draws an RGBA image scaled into a rectangle (nearest pixel).
    fn image(&mut self, image: &Rgba, x: f64, y: f64, width: f64, height: f64) {
        if image.width == 0 || image.height == 0 || width < 1.0 || height < 1.0 {
            return;
        }
        #[allow(clippy::cast_possible_truncation)]
        let (left, top, columns, rows) = (
            x.round() as i64,
            y.round() as i64,
            width.round() as i64,
            height.round() as i64,
        );
        for row in 0..rows {
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                clippy::cast_precision_loss
            )]
            let source_y = ((row as f64 + 0.5) * f64::from(image.height) / height) as usize;
            for column in 0..columns {
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    clippy::cast_precision_loss
                )]
                let source_x = ((column as f64 + 0.5) * f64::from(image.width) / width) as usize;
                let index = (source_y.min(image.height as usize - 1) * image.width as usize
                    + source_x.min(image.width as usize - 1))
                    * 4;
                let pixel = &image.pixels[index..index + 4];
                self.blend(
                    left + column,
                    top + row,
                    [pixel[0], pixel[1], pixel[2]],
                    f32::from(pixel[3]) / 255.0,
                );
            }
        }
    }

    /// Fills a triangle.
    fn triangle(&mut self, points: [(f64, f64); 3], color: [u8; 3]) {
        let min_x = points
            .iter()
            .map(|p| p.0)
            .fold(f64::INFINITY, f64::min)
            .floor();
        let max_x = points
            .iter()
            .map(|p| p.0)
            .fold(f64::NEG_INFINITY, f64::max)
            .ceil();
        let min_y = points
            .iter()
            .map(|p| p.1)
            .fold(f64::INFINITY, f64::min)
            .floor();
        let max_y = points
            .iter()
            .map(|p| p.1)
            .fold(f64::NEG_INFINITY, f64::max)
            .ceil();
        let edge = |a: (f64, f64), b: (f64, f64), p: (f64, f64)| {
            (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
        };
        let area = edge(points[0], points[1], points[2]);
        #[allow(clippy::cast_possible_truncation)]
        for row in min_y as i64..=max_y as i64 {
            for column in min_x as i64..=max_x as i64 {
                #[allow(clippy::cast_precision_loss)]
                let p = (column as f64 + 0.5, row as f64 + 0.5);
                let inside = [
                    edge(points[0], points[1], p),
                    edge(points[1], points[2], p),
                    edge(points[2], points[0], p),
                ]
                .iter()
                .all(|value| value * area >= 0.0);
                if inside {
                    self.blend(column, row, color, 1.0);
                }
            }
        }
    }
}

/// A decoded RGBA image.
pub(crate) struct Rgba {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// Decodes a PNG into RGBA (palette and grey images too).
pub(crate) fn decode_png(bytes: &[u8]) -> Option<Rgba> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut buffer = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buffer).ok()?;
    let pixels = &buffer[..info.buffer_size()];
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => pixels.to_vec(),
        png::ColorType::Rgb => pixels
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => pixels
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Grayscale => pixels.iter().flat_map(|g| [*g, *g, *g, 255]).collect(),
        png::ColorType::Indexed => return None,
    };
    Some(Rgba {
        width: info.width,
        height: info.height,
        pixels: rgba,
    })
}

/// Text drawing: a system font when found, otherwise the built-in 8 × 8 bitmap font.
enum TextFont {
    Outline(FontVec),
    Bitmap,
}

/// Font files tried in order (the first that loads wins); `TASTEGEO_PRINT_FONT` comes first.
const FONT_CANDIDATES: &[&str] = &[
    "C:\\Windows\\Fonts\\malgun.ttf",
    "C:\\Windows\\Fonts\\gulim.ttc",
    "/usr/share/fonts/truetype/nanum/NanumGothic.ttf",
    "/usr/share/fonts/nanum/NanumGothic.ttf",
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/google-noto-sans-cjk-fonts/NotoSansCJK-Regular.ttc",
    "/System/Library/Fonts/AppleSDGothicNeo.ttc",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/dejavu/DejaVuSans.ttf",
    "C:\\Windows\\Fonts\\arial.ttf",
];

fn text_font() -> &'static TextFont {
    static FONT: OnceLock<TextFont> = OnceLock::new();
    FONT.get_or_init(|| {
        let configured = std::env::var("TASTEGEO_PRINT_FONT").ok();
        configured
            .iter()
            .map(String::as_str)
            .chain(FONT_CANDIDATES.iter().copied())
            .find_map(|path| {
                let metadata = std::fs::metadata(path).ok()?;
                if metadata.len() > 64 * 1024 * 1024 {
                    return None;
                }
                FontVec::try_from_vec_and_index(std::fs::read(path).ok()?, 0).ok()
            })
            .map_or(TextFont::Bitmap, TextFont::Outline)
    })
}

/// The width of `text` at `size` pixels.
fn text_width(text: &str, size: f64) -> f64 {
    match text_font() {
        #[allow(clippy::cast_possible_truncation)]
        TextFont::Outline(font) => {
            let scaled = font.as_scaled(PxScale::from(size as f32));
            let mut width = 0.0f32;
            let mut previous = None;
            for character in text.chars() {
                let id = scaled.glyph_id(character);
                if let Some(previous) = previous {
                    width += scaled.kern(previous, id);
                }
                width += scaled.h_advance(id);
                previous = Some(id);
            }
            f64::from(width)
        }
        #[allow(clippy::cast_precision_loss)]
        TextFont::Bitmap => text.chars().count() as f64 * size * 0.75,
    }
}

/// Draws `text` with its baseline at `y`; returns its width.
fn draw_text(canvas: &mut Canvas, text: &str, x: f64, y: f64, size: f64, color: [u8; 3]) -> f64 {
    match text_font() {
        TextFont::Outline(font) => {
            #[allow(clippy::cast_possible_truncation)]
            let scale = PxScale::from(size as f32);
            let scaled = font.as_scaled(scale);
            #[allow(clippy::cast_possible_truncation)]
            let (mut caret, baseline) = (x as f32, y as f32);
            let mut previous = None;
            for character in text.chars() {
                let id = scaled.glyph_id(character);
                if let Some(previous) = previous {
                    caret += scaled.kern(previous, id);
                }
                let glyph = id.with_scale_and_position(scale, point(caret, baseline));
                caret += scaled.h_advance(id);
                previous = Some(id);
                if let Some(outlined) = font.outline_glyph(glyph) {
                    let bounds = outlined.px_bounds();
                    #[allow(clippy::cast_possible_truncation)]
                    let (left, top) = (bounds.min.x as i64, bounds.min.y as i64);
                    outlined.draw(|gx, gy, coverage| {
                        canvas.blend(left + i64::from(gx), top + i64::from(gy), color, coverage);
                    });
                }
            }
            f64::from(caret) - x
        }
        TextFont::Bitmap => {
            use font8x8::UnicodeFonts as _;
            let cell = size * 0.75;
            let dot = cell / 8.0;
            let mut caret = x;
            for character in text.chars() {
                let glyph = font8x8::BASIC_FONTS
                    .get(character)
                    .or_else(|| font8x8::BASIC_FONTS.get('?'))
                    .unwrap_or([0; 8]);
                for (row, bits) in glyph.iter().enumerate() {
                    for column in 0..8 {
                        if bits & (1 << column) != 0 {
                            #[allow(clippy::cast_precision_loss)]
                            canvas.fill(
                                caret + f64::from(column) * dot,
                                y - cell + row as f64 * dot,
                                dot.max(1.0),
                                dot.max(1.0),
                                color,
                            );
                        }
                    }
                }
                caret += cell;
            }
            caret - x
        }
    }
}

/// Cuts `text` with an ellipsis to fit `width`.
fn fit_text(text: &str, size: f64, width: f64) -> String {
    if text_width(text, size) <= width {
        return text.to_owned();
    }
    let mut characters: Vec<char> = text.chars().collect();
    while !characters.is_empty() {
        characters.pop();
        let candidate: String = characters.iter().collect::<String>() + "…";
        if text_width(&candidate, size) <= width {
            return candidate;
        }
    }
    String::new()
}

// ── Page ─────────────────────────────────────────────────────────────────────────────────────────

/// What the page shows besides the layout.
pub(crate) struct PageContent<'a> {
    pub request: &'a PrintRequest,
    pub layout: Layout,
    pub extent: MapExtent,
    pub dpi: f64,
    pub map: Option<Rgba>,
    pub legends: Vec<(String, Option<Rgba>)>,
    pub date: String,
}

const INK: [u8; 3] = [24, 24, 27];
const MUTED: [u8; 3] = [100, 100, 110];

/// Draws the whole page.
#[allow(clippy::too_many_lines)]
pub(crate) fn draw_page(content: &PageContent<'_>) -> Canvas {
    let px = |mm: f64| mm / MM_PER_INCH * content.dpi;
    let layout = content.layout;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let mut canvas = Canvas::new(
        px(layout.page_width).round() as u32,
        px(layout.page_height).round() as u32,
    );
    let line = px(0.3).max(1.0);

    if let (Some(area), Some(title)) = (layout.title, content.request.title.as_deref()) {
        let size = px(6.5);
        let title = fit_text(title.trim(), size, px(area.width));
        draw_text(
            &mut canvas,
            &title,
            px(area.x),
            px(area.y) + size,
            size,
            INK,
        );
        if let Some(comment) = content
            .request
            .comment
            .as_deref()
            .filter(|comment| !comment.trim().is_empty())
        {
            let small = px(3.6);
            let comment = fit_text(comment.trim(), small, px(area.width));
            draw_text(
                &mut canvas,
                &comment,
                px(area.x),
                px(area.y + TITLE_MM) + small * 0.9,
                small,
                MUTED,
            );
        }
    }

    let map = layout.map;
    if let Some(image) = &content.map {
        canvas.image(image, px(map.x), px(map.y), px(map.width), px(map.height));
    }
    canvas.stroke(
        px(map.x),
        px(map.y),
        px(map.width),
        px(map.height),
        line,
        INK,
    );

    if content.request.north_arrow {
        let size = px(9.0);
        let centre_x = px(map.x + map.width) - px(4.0) - size / 2.0;
        let top = px(map.y) + px(4.0);
        canvas.fill(
            centre_x - size * 0.55,
            top - px(1.0),
            size * 1.1,
            size * 1.55,
            [255, 255, 255],
        );
        canvas.triangle(
            [
                (centre_x, top + size * 0.35),
                (centre_x - size * 0.32, top + size * 1.3),
                (centre_x, top + size * 1.05),
            ],
            INK,
        );
        canvas.triangle(
            [
                (centre_x, top + size * 0.35),
                (centre_x + size * 0.32, top + size * 1.3),
                (centre_x, top + size * 1.05),
            ],
            MUTED,
        );
        let letter = size * 0.4;
        let width = text_width("N", letter);
        draw_text(
            &mut canvas,
            "N",
            centre_x - width / 2.0,
            top + letter * 0.85,
            letter,
            INK,
        );
    }

    if let Some(area) = layout.legend {
        let mut y = px(area.y);
        let bottom = px(area.y + area.height);
        let heading = px(4.2);
        draw_text(
            &mut canvas,
            &fit_text(
                content
                    .request
                    .legend_title
                    .as_deref()
                    .map_or("Legend", str::trim),
                heading,
                px(area.width),
            ),
            px(area.x),
            y + heading,
            heading,
            INK,
        );
        y += heading + px(3.0);
        let name_size = px(3.2);
        for (name, image) in &content.legends {
            if y + name_size > bottom {
                break;
            }
            let label = fit_text(name, name_size, px(area.width));
            draw_text(
                &mut canvas,
                &label,
                px(area.x),
                y + name_size,
                name_size,
                INK,
            );
            y += name_size + px(1.5);
            if let Some(image) = image {
                // Legend images are drawn at 90 DPI; keep their size on paper.
                let scale = content.dpi / 90.0;
                let (mut width, mut height) = (
                    f64::from(image.width) * scale,
                    f64::from(image.height) * scale,
                );
                if width > px(area.width) {
                    height *= px(area.width) / width;
                    width = px(area.width);
                }
                if y + height > bottom {
                    height = (bottom - y).max(0.0);
                }
                canvas.image(image, px(area.x), y, width, height);
                y += height + px(4.0);
            }
        }
    }

    let footer = layout.footer;
    let text_size = px(3.2);
    let baseline = px(footer.y + footer.height) - px(1.5);
    if content.request.scale_bar {
        let target = px(40.0) / content.dpi * MM_PER_INCH / 1000.0 * content.extent.scale;
        let metres = scale_bar_metres(target);
        let width = metres * 1000.0 / content.extent.scale / MM_PER_INCH * content.dpi;
        let (x, y, height) = (px(footer.x), px(footer.y) + px(2.0), px(1.6));
        for segment in 0..4 {
            let left = x + width * f64::from(segment) / 4.0;
            if segment % 2 == 0 {
                canvas.fill(left, y, width / 4.0, height, INK);
            }
        }
        canvas.stroke(x, y, width, height, line, INK);
        draw_text(&mut canvas, "0", x, baseline, text_size, INK);
        let label = distance_label(metres);
        let label_width = text_width(&label, text_size);
        draw_text(
            &mut canvas,
            &label,
            x + width - label_width / 2.0,
            baseline,
            text_size,
            INK,
        );
    }
    let centre = format!(
        "{} · {}",
        scale_label(content.extent.scale),
        content.request.crs
    );
    let centre_width = text_width(&centre, text_size);
    draw_text(
        &mut canvas,
        &centre,
        px(footer.x + footer.width / 2.0) - centre_width / 2.0,
        baseline,
        text_size,
        INK,
    );
    let date_width = text_width(&content.date, text_size);
    draw_text(
        &mut canvas,
        &content.date,
        px(footer.x + footer.width) - date_width,
        baseline,
        text_size,
        MUTED,
    );
    canvas
}

// ── Output ───────────────────────────────────────────────────────────────────────────────────────

/// A PDF text string (UTF-16 with a byte order mark, in hex).
fn pdf_text(text: &str) -> String {
    let mut hex = String::from("<FEFF");
    for unit in text.encode_utf16() {
        let _ = write!(hex, "{unit:04X}");
    }
    hex.push('>');
    hex
}

/// A PDF page the size of a map picture (a pixel is a point), with the picture on white.
pub(crate) fn map_pdf(png: &[u8]) -> Option<Vec<u8>> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png))
        .read_info()
        .ok()?;
    let (width, height) = (reader.info().width, reader.info().height);
    if reader.output_color_type() != (png::ColorType::Rgba, png::BitDepth::Eight) {
        return None;
    }
    let mut rgba = vec![0; reader.output_buffer_size()];
    reader.next_frame(&mut rgba).ok()?;
    let pixels = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[red, green, blue, alpha]| {
            [red, green, blue].map(|value| {
                let alpha = u32::from(alpha);
                let shown = u32::from(value) * alpha + 255 * (255 - alpha);
                u8::try_from((shown + 127) / 255).unwrap_or(255)
            })
        })
        .collect();
    let canvas = Canvas {
        width,
        height,
        pixels,
    };
    let millimetres = |pixels: u32| f64::from(pixels) / 72.0 * MM_PER_INCH;
    let date = chrono::Utc::now().format("%Y%m%d%H%M%SZ").to_string();
    Some(pdf(
        &canvas,
        (millimetres(width), millimetres(height)),
        None,
        &date,
    ))
}

/// A one-page PDF holding the page image at the paper size.
pub(crate) fn pdf(
    canvas: &Canvas,
    page_mm: (f64, f64),
    title: Option<&str>,
    date: &str,
) -> Vec<u8> {
    let points = (
        page_mm.0 / MM_PER_INCH * 72.0,
        page_mm.1 / MM_PER_INCH * 72.0,
    );
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    let _ = encoder.write_all(&canvas.pixels);
    let image = encoder.finish().unwrap_or_default();
    let content = format!("q {:.3} 0 0 {:.3} 0 0 cm /Im0 Do Q", points.0, points.1);
    let mut info = format!(
        "<< /Producer {} /CreationDate (D:{date})",
        pdf_text("TASTEGEO")
    );
    if let Some(title) = title.filter(|title| !title.trim().is_empty()) {
        let _ = write!(info, " /Title {}", pdf_text(title.trim()));
    }
    info.push_str(" >>");

    let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    let mut object = |out: &mut Vec<u8>, body: &[u8]| {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", offsets.len()).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    object(&mut out, b"<< /Type /Catalog /Pages 2 0 R >>");
    object(&mut out, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    object(
        &mut out,
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.3} {:.3}] /Resources << /XObject << /Im0 5 0 R >> >> /Contents 4 0 R >>",
            points.0, points.1
        )
        .as_bytes(),
    );
    object(
        &mut out,
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len() + 1
        )
        .as_bytes(),
    );
    let mut image_object = format!(
        "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n",
        canvas.width,
        canvas.height,
        image.len()
    )
    .into_bytes();
    image_object.extend_from_slice(&image);
    image_object.extend_from_slice(b"\nendstream");
    object(&mut out, &image_object);
    object(&mut out, info.as_bytes());
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes(),
    );
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R /Info {} 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            offsets.len() + 1,
            offsets.len()
        )
        .as_bytes(),
    );
    out
}

/// The page as an RGB PNG.
pub(crate) fn png(canvas: &Canvas) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, canvas.width, canvas.height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    if let Ok(mut writer) = encoder.write_header() {
        let _ = writer.write_image_data(&canvas.pixels);
    }
    out
}

// ── REST ─────────────────────────────────────────────────────────────────────────────────────────

/// Fetches a WMS image as the caller; `Err` carries a status the caller should see (401 / 403).
async fn wms_image(
    state: &AppState,
    client_ip: Option<Extension<ResolvedClientIp>>,
    headers: &HeaderMap,
    query: String,
) -> Result<Option<Rgba>, (StatusCode, String)> {
    let response = Box::pin(dispatch_ows(
        state.clone(),
        client_ip,
        headers.clone(),
        Some(query),
        axum::body::Bytes::new(),
        Some(tastegeo_ogc_common::Service::Wms),
        None,
    ))
    .await;
    let status = response.status();
    let is_image = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("image/png"));
    let body = axum::body::to_bytes(response.into_body(), state.limits.max_output_bytes)
        .await
        .unwrap_or_default();
    if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
        return Err((status, "the map layers may not be read".to_owned()));
    }
    if !status.is_success() || !is_image {
        let text = String::from_utf8_lossy(&body);
        let reason = text
            .split("ServiceException")
            .nth(1)
            .and_then(|part| part.split_once('>'))
            .and_then(|(_, rest)| rest.split('<').next())
            .unwrap_or(&text)
            .trim()
            .chars()
            .take(300)
            .collect::<String>();
        return Err((StatusCode::BAD_REQUEST, reason));
    }
    Ok(decode_png(&body))
}

/// `POST /rest/print` — the page as PDF (or PNG).
#[allow(clippy::too_many_lines)]
pub(crate) async fn rest_print(
    axum::extract::State(state): axum::extract::State<AppState>,
    client_ip: Option<Extension<ResolvedClientIp>>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    let principal = match authorize_rest_collection(&state, &headers, Action::Read, "print") {
        Ok(principal) => principal,
        Err(denial) => return rest_denial(&state, &headers, Action::Read, denial),
    };
    let Ok(request) = serde_json::from_slice::<PrintRequest>(&body) else {
        return (StatusCode::BAD_REQUEST, "invalid print request document").into_response();
    };
    let crs = match validate(&request) {
        Ok(crs) => crs,
        Err(reason) => {
            return (
                StatusCode::BAD_REQUEST,
                format!("invalid print request: {reason}"),
            )
                .into_response();
        }
    };
    let layout = layout(&request);
    let extent = map_extent(
        request.bbox,
        crs,
        request.scale,
        (layout.map.width, layout.map.height),
    );
    // The map image stays within what the WMS renders; a large page prints at a lower DPI.
    let requested = f64::from(request.dpi.unwrap_or(150));
    let dpi = requested
        .min(MAX_MAP_PIXELS * MM_PER_INCH / layout.map.width.max(layout.map.height))
        .floor();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (width, height) = (
        (layout.map.width / MM_PER_INCH * dpi).round() as u32,
        (layout.map.height / MM_PER_INCH * dpi).round() as u32,
    );
    let styles = request
        .layers
        .iter()
        .enumerate()
        .map(|(index, _)| request.styles.get(index).cloned().unwrap_or_default())
        .collect::<Vec<_>>();
    // Each query is finished before an await (the serializer is not `Send`).
    let map_query = {
        let mut query = form_urlencoded::Serializer::new(String::new());
        query
            .append_pair("SERVICE", "WMS")
            .append_pair("VERSION", "1.1.1")
            .append_pair("REQUEST", "GetMap")
            .append_pair("LAYERS", &request.layers.join(","))
            .append_pair("STYLES", &styles.join(","))
            .append_pair("SRS", &crs.canonical())
            .append_pair(
                "BBOX",
                &extent
                    .bbox
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(","),
            )
            .append_pair("WIDTH", &width.to_string())
            .append_pair("HEIGHT", &height.to_string())
            .append_pair("FORMAT", "image/png")
            .append_pair("TRANSPARENT", "TRUE")
            .append_pair("DPI", &format!("{dpi:.0}"));
        if let Some(time) = request.time.as_deref().filter(|time| !time.is_empty()) {
            query.append_pair("TIME", time);
        }
        query.finish()
    };
    let map = match wms_image(&state, client_ip, &headers, map_query).await {
        Ok(map) => map,
        Err((status, reason)) => {
            return (status, format!("the map could not be drawn: {reason}")).into_response();
        }
    };
    let mut legends = Vec::new();
    if request.legend {
        for (layer, style) in request.layers.iter().zip(&styles) {
            let query = {
                let mut query = form_urlencoded::Serializer::new(String::new());
                query
                    .append_pair("SERVICE", "WMS")
                    .append_pair("VERSION", "1.1.1")
                    .append_pair("REQUEST", "GetLegendGraphic")
                    .append_pair("LAYER", layer)
                    .append_pair("FORMAT", "image/png");
                if !style.is_empty() {
                    query.append_pair("STYLE", style);
                }
                query.finish()
            };
            let image = wms_image(&state, client_ip, &headers, query)
                .await
                .ok()
                .flatten();
            legends.push((layer.clone(), image));
        }
    }
    let date = chrono::Local::now();
    let pdf_date = date.format("%Y%m%d%H%M%S").to_string();
    let page_date = date.format("%Y-%m-%d").to_string();
    let as_png = request.format.as_deref() == Some("png");
    let page_mm = (layout.page_width, layout.page_height);
    let output = tokio::task::spawn_blocking(move || {
        let canvas = draw_page(&PageContent {
            request: &request,
            layout,
            extent,
            dpi,
            map,
            legends,
            date: page_date,
        });
        if as_png {
            png(&canvas)
        } else {
            pdf(&canvas, page_mm, request.title.as_deref(), &pdf_date)
        }
    })
    .await;
    let Ok(output) = output else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            "the page could not be drawn",
        )
            .into_response();
    };
    emit_rest_success(&state, &headers, &principal, Action::Read, "print");
    let mut response = output.into_response();
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(if as_png {
            "image/png"
        } else {
            "application/pdf"
        }),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static(if as_png {
            "attachment; filename=map.png"
        } else {
            "attachment; filename=map.pdf"
        }),
    );
    for (name, value) in [
        ("x-print-scale", format!("{:.0}", extent.scale)),
        ("x-print-dpi", format!("{dpi:.0}")),
        (
            "x-print-bbox",
            extent
                .bbox
                .iter()
                .map(|value| format!("{value:.3}"))
                .collect::<Vec<_>>()
                .join(","),
        ),
    ] {
        if let Ok(value) = HeaderValue::from_str(&value) {
            headers.insert(name, value);
        }
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> PrintRequest {
        serde_json::from_value(serde_json::json!({
            "layers": ["demo:roads"],
            "bbox": [14_126_000.0, 4_509_000.0, 14_149_000.0, 4_516_000.0],
            "title": "서울 도로망",
        }))
        .unwrap()
    }

    #[test]
    fn lays_out_title_map_legend_and_footer() {
        let page = layout(&request());
        assert_eq!((page.page_width, page.page_height), (210.0, 297.0));
        let title = page.title.unwrap();
        assert!((title.height - TITLE_MM).abs() < f64::EPSILON);
        assert!((page.map.y - (MARGIN_MM + TITLE_MM + GAP_MM)).abs() < 1e-9);
        let legend = page.legend.unwrap();
        assert!((page.map.x + page.map.width + GAP_MM - legend.x).abs() < 1e-9);
        assert!((page.footer.y + page.footer.height - (297.0 - MARGIN_MM)).abs() < 1e-9);

        let mut wide = request();
        wide.paper = Paper::A3;
        wide.orientation = Orientation::Landscape;
        wide.legend = false;
        wide.title = None;
        let page = layout(&wide);
        assert_eq!((page.page_width, page.page_height), (420.0, 297.0));
        assert!(page.title.is_none() && page.legend.is_none());
        assert!((page.map.width - 400.0).abs() < 1e-9);
    }

    #[test]
    fn fits_the_area_or_keeps_the_given_scale() {
        let crs = tastegeo_crs::CrsId::Epsg(3857);
        // 2,000 m × 1,000 m into a 200 mm × 200 mm frame: the width sets 1:10,000.
        let fitted = map_extent([0.0, 0.0, 2000.0, 1000.0], crs, None, (200.0, 200.0));
        assert!((fitted.scale - 10_000.0).abs() < 1e-6);
        assert!((fitted.bbox[3] - fitted.bbox[1] - 2000.0).abs() < 1e-6);
        let fixed = map_extent(
            [0.0, 0.0, 2000.0, 1000.0],
            crs,
            Some(5000.0),
            (200.0, 100.0),
        );
        assert_eq!(fixed.bbox, [500.0, 250.0, 1500.0, 750.0]);
        // Degrees: a degree of longitude is shorter at 60° north.
        let geographic = map_extent(
            [10.0, 59.0, 12.0, 61.0],
            tastegeo_crs::CrsId::Epsg(4326),
            Some(1_000_000.0),
            (100.0, 100.0),
        );
        let width = geographic.bbox[2] - geographic.bbox[0];
        let height = geographic.bbox[3] - geographic.bbox[1];
        assert!((width / height - 2.0).abs() < 0.01, "{width} {height}");
    }

    #[test]
    fn labels_scale_and_distances() {
        assert_eq!(scale_label(25_000.0), "1:25,000");
        assert_eq!(scale_label(1_250_000.4), "1:1,250,000");
        assert_eq!(scale_label(500.0), "1:500");
        assert!((scale_bar_metres(1234.0) - 1000.0).abs() < f64::EPSILON);
        assert!((scale_bar_metres(380.0) - 200.0).abs() < f64::EPSILON);
        assert!((scale_bar_metres(7.0) - 5.0).abs() < f64::EPSILON);
        assert_eq!(distance_label(2000.0), "2 km");
        assert_eq!(distance_label(500.0), "500 m");
    }

    #[test]
    fn refuses_bad_requests() {
        assert!(validate(&request()).is_ok());
        let mut bad = request();
        bad.layers = vec!["x y".into()];
        assert!(validate(&bad).is_err());
        let mut bad = request();
        bad.bbox = [1.0, 0.0, 0.0, 1.0];
        assert!(validate(&bad).is_err());
        let mut bad = request();
        bad.dpi = Some(600);
        assert!(validate(&bad).is_err());
        let mut bad = request();
        bad.format = Some("svg".into());
        assert!(validate(&bad).is_err());
        assert!(
            serde_json::from_value::<PrintRequest>(
                serde_json::json!({ "layers": ["a"], "bbox": [0, 0, 1, 1], "colour": "red" })
            )
            .is_err()
        );
    }

    #[test]
    fn writes_a_pdf_with_the_page_image() {
        let request = request();
        let page = layout(&request);
        let extent = map_extent(
            request.bbox,
            tastegeo_crs::CrsId::Epsg(3857),
            None,
            (page.map.width, page.map.height),
        );
        let map = Rgba {
            width: 2,
            height: 2,
            pixels: vec![255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 0, 0, 0, 0],
        };
        let canvas = draw_page(&PageContent {
            request: &request,
            layout: page,
            extent,
            dpi: 72.0,
            map: Some(map),
            legends: vec![("demo:roads".into(), None)],
            date: "2026-10-12".into(),
        });
        assert_eq!((canvas.width, canvas.height), (595, 842));
        assert_eq!(canvas.pixels.len(), 595 * 842 * 3);
        // Something was drawn (map, frame, text), and the margin is still white.
        assert!(canvas.pixels.iter().any(|value| *value < 200));
        assert_eq!(&canvas.pixels[..3], &[255, 255, 255]);
        let document = pdf(
            &canvas,
            (page.page_width, page.page_height),
            request.title.as_deref(),
            "20261012000000",
        );
        let text = String::from_utf8_lossy(&document);
        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.contains("/MediaBox [0 0 595.276 841.890]"));
        assert!(text.contains("/Width 595 /Height 842"));
        assert!(text.contains("/Title <FEFFC11CC6B80020B3C4B85CB9DD>"));
        assert!(text.trim_end().ends_with("%%EOF"));
        // The cross-reference table points at each object.
        let start = text
            .rsplit("startxref\n")
            .next()
            .unwrap()
            .lines()
            .next()
            .unwrap()
            .parse::<usize>()
            .unwrap();
        assert!(document[start..].starts_with(b"xref"));
        for (number, line) in String::from_utf8_lossy(&document[start..])
            .lines()
            .skip(3)
            .take(6)
            .enumerate()
        {
            let offset = line[..10].parse::<usize>().unwrap();
            assert!(
                document[offset..].starts_with(format!("{} 0 obj", number + 1).as_bytes()),
                "{line}"
            );
        }
        let image = png(&canvas);
        assert!(decode_png(&image).is_some_and(|decoded| decoded.width == 595));
    }
}

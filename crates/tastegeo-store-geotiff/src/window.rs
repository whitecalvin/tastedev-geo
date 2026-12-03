//! Decode only TIFF coding units intersecting the requested source rectangle.
use super::{
    Capability, CoverageSchema, Decoder, DecodingResult, Overview, QueryContext, RasterQuery, Read,
    Seek, StoreError, Tag, cancelled,
};

#[derive(Clone, Copy, Debug)]
pub(super) struct Region {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    /// Every `step`-th column and row of the region is kept (1: all of them).
    pub step: u32,
}

impl Region {
    /// The kept columns and rows.
    pub fn kept(&self) -> (u32, u32) {
        (
            self.width.div_ceil(self.step),
            self.height.div_ceil(self.step),
        )
    }

    /// Widens the step until the kept pixels fit `max_bytes`, so a wide view of a large image
    /// without overviews is drawn from sampled pixels instead of being refused.
    pub fn fitting(mut self, pixel_bytes: usize, max_bytes: usize) -> Self {
        let limit = u64::try_from(max_bytes / pixel_bytes.max(1)).unwrap_or(u64::MAX);
        while self.step < self.width.max(self.height) {
            let (columns, rows) = self.kept();
            if u64::from(columns) * u64::from(rows) <= limit {
                break;
            }
            self.step += 1;
        }
        self
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn for_query(
        schema: &CoverageSchema,
        query: &RasterQuery,
        overview: Overview,
        grid: (u32, u32),
    ) -> Self {
        let x = |value: f64| {
            (value - schema.envelope.min_x) / (schema.envelope.max_x - schema.envelope.min_x)
                * f64::from(grid.0)
        };
        let y = |value: f64| {
            (schema.envelope.max_y - value) / (schema.envelope.max_y - schema.envelope.min_y)
                * f64::from(grid.1)
        };
        // Include the cubic halo and the existing grid rounding tolerance. Clamp at
        // the real image edge, not at the requested window's edge.
        let x0 = (x(query.envelope.min_x).floor() - 3.0).clamp(0.0, f64::from(overview.width - 1))
            as u32;
        let y0 = (y(query.envelope.max_y).floor() - 3.0).clamp(0.0, f64::from(overview.height - 1))
            as u32;
        let x1 = (x(query.envelope.max_x).ceil() + 3.0)
            .clamp(f64::from(x0 + 1), f64::from(overview.width)) as u32;
        let y1 = (y(query.envelope.min_y).ceil() + 3.0)
            .clamp(f64::from(y0 + 1), f64::from(overview.height)) as u32;
        Self {
            x: x0,
            y: y0,
            width: x1 - x0,
            height: y1 - y0,
            step: 1,
        }
    }
}

struct Layout {
    planar: bool,
    cw: u32,
    ch: u32,
    across: u32,
    per_plane: u32,
    length: usize,
}
fn layout<R: Read + Seek>(
    decoder: &mut Decoder<R>,
    region: Region,
    bands: usize,
) -> Result<Layout, StoreError> {
    let (width, height) = decoder.dimensions().map_err(|_| StoreError::Backend)?;
    let (cw, ch) = decoder.chunk_dimensions();
    if cw == 0
        || ch == 0
        || region.width == 0
        || region.height == 0
        || region.x.checked_add(region.width).is_none_or(|v| v > width)
        || region
            .y
            .checked_add(region.height)
            .is_none_or(|v| v > height)
    {
        return Err(StoreError::InvalidQuery);
    }
    let planar = decoder
        .get_tag_u16_vec(Tag::PlanarConfiguration)
        .ok()
        .and_then(|v| v.first().copied())
        .unwrap_or(1)
        == 2;
    let across = width.div_ceil(cw);
    let per_plane = across
        .checked_mul(height.div_ceil(ch))
        .ok_or(StoreError::RasterLimitExceeded)?;
    let (columns, rows) = region.kept();
    let length = usize::try_from(u64::from(columns) * u64::from(rows))
        .ok()
        .and_then(|n| n.checked_mul(bands))
        .ok_or(StoreError::RasterLimitExceeded)?;
    Ok(Layout {
        planar,
        cw,
        ch,
        across,
        per_plane,
        length,
    })
}

/// The kept positions inside `[from, to)`, as (source position, kept index).
fn kept_between(start: u32, step: u32, from: u32, to: u32) -> impl Iterator<Item = (u32, u32)> {
    let first = (from.max(start) - start).div_ceil(step);
    (first..).map_while(move |index| {
        let at = u64::from(start) + u64::from(index) * u64::from(step);
        u32::try_from(at)
            .ok()
            .filter(|at| *at < to)
            .map(|at| (at, index))
    })
}

pub(super) fn decode<R: Read + Seek>(
    decoder: &mut Decoder<R>,
    region: Region,
    bands: usize,
    requested: &[usize],
    context: &QueryContext,
    max_bytes: usize,
) -> Result<DecodingResult, StoreError> {
    let Layout {
        planar,
        cw,
        ch,
        across,
        per_plane,
        length,
    } = layout(decoder, region, bands)?;
    let (columns, _) = region.kept();
    let (end_x, end_y) = (region.x + region.width, region.y + region.height);
    let mut output = None;
    for plane in 0..if planar { bands } else { 1 } {
        if planar && !requested.contains(&plane) {
            continue;
        }
        for cy in region.y / ch..=(region.y + region.height - 1) / ch {
            for cx in region.x / cw..=(region.x + region.width - 1) / cw {
                cancelled(context)?;
                let index = u32::try_from(plane)
                    .ok()
                    .and_then(|p| p.checked_mul(per_plane))
                    .and_then(|p| p.checked_add(cy * across + cx))
                    .ok_or(StoreError::RasterLimitExceeded)?;
                let (dw, dh) = decoder.chunk_data_dimensions(index);
                let kept_columns =
                    || kept_between(region.x, region.step, cx * cw, end_x.min(cx * cw + dw));
                let kept_rows =
                    || kept_between(region.y, region.step, cy * ch, end_y.min(cy * ch + dh));
                if kept_columns().next().is_none() || kept_rows().next().is_none() {
                    continue;
                }
                let data = decoder.read_chunk(index).map_err(|_| StoreError::Backend)?;
                cancelled(context)?;
                let (x, y) = (cx * cw, cy * ch);
                macro_rules! copy {
                    ($variant:ident,$values:ident) => {{
                        let bytes = length
                            .checked_mul(std::mem::size_of_val(
                                $values.first().ok_or(StoreError::Backend)?,
                            ))
                            .ok_or(StoreError::RasterLimitExceeded)?;
                        if bytes > max_bytes {
                            return Err(StoreError::RasterLimitExceeded);
                        }
                        if output.is_none() {
                            output =
                                Some(DecodingResult::$variant(vec![Default::default(); length]));
                        }
                        let Some(DecodingResult::$variant(out)) = &mut output else {
                            return Err(StoreError::Backend);
                        };
                        for (sy, row) in kept_rows() {
                            cancelled(context)?;
                            for (sx, column) in kept_columns() {
                                let source = usize::try_from(
                                    u64::from(sy - y) * u64::from(dw) + u64::from(sx - x),
                                )
                                .map_err(|_| StoreError::RasterLimitExceeded)?;
                                let dest = usize::try_from(
                                    u64::from(row) * u64::from(columns) + u64::from(column),
                                )
                                .map_err(|_| StoreError::RasterLimitExceeded)?;
                                if planar {
                                    out[dest * bands + plane] =
                                        *$values.get(source).ok_or(StoreError::Backend)?;
                                } else {
                                    let src = $values
                                        .get(source * bands..(source + 1) * bands)
                                        .ok_or(StoreError::Backend)?;
                                    out.get_mut(dest * bands..(dest + 1) * bands)
                                        .ok_or(StoreError::Backend)?
                                        .copy_from_slice(src);
                                }
                            }
                        }
                    }};
                }
                match data {
                    DecodingResult::U8(v) => copy!(U8, v),
                    DecodingResult::U16(v) => copy!(U16, v),
                    DecodingResult::U32(v) => copy!(U32, v),
                    DecodingResult::I16(v) => copy!(I16, v),
                    DecodingResult::I32(v) => copy!(I32, v),
                    DecodingResult::F32(v) => copy!(F32, v),
                    DecodingResult::F64(v) => copy!(F64, v),
                    _ => return Err(StoreError::UnsupportedCapability(Capability::RasterWindow)),
                }
            }
        }
    }
    output.ok_or(StoreError::Backend)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, SeekFrom};
    use std::sync::{Arc, Mutex};
    use tiff::encoder::{TiffEncoder, colortype::Gray8};
    struct Traced {
        inner: Cursor<Vec<u8>>,
        reads: Arc<Mutex<Vec<(u64, usize)>>>,
    }
    impl Read for Traced {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            let position = self.inner.position();
            let count = self.inner.read(buffer)?;
            self.reads.lock().unwrap().push((position, count));
            Ok(count)
        }
    }
    impl Seek for Traced {
        fn seek(&mut self, from: SeekFrom) -> std::io::Result<u64> {
            self.inner.seek(from)
        }
    }
    #[test]
    fn small_window_reads_only_intersecting_real_source_strips_and_preserves_values() {
        let mut bytes = Cursor::new(Vec::new());
        let values = (0..256 * 256)
            .map(|n| u8::try_from(n % 251).unwrap())
            .collect::<Vec<_>>();
        {
            let mut encoder = TiffEncoder::new(&mut bytes).unwrap();
            let mut image = encoder.new_image::<Gray8>(256, 256).unwrap();
            image.rows_per_strip(8).unwrap();
            image.write_data(&values).unwrap();
        }
        let reads = Arc::new(Mutex::new(Vec::new()));
        let mut decoder = Decoder::new(Traced {
            inner: Cursor::new(bytes.into_inner()),
            reads: Arc::clone(&reads),
        })
        .unwrap();
        let offsets = decoder.get_tag_u64_vec(Tag::StripOffsets).unwrap();
        let counts = decoder.get_tag_u64_vec(Tag::StripByteCounts).unwrap();
        reads.lock().unwrap().clear();
        let region = Region {
            x: 71,
            y: 70,
            width: 3,
            height: 3,
            step: 1,
        };
        let result = decode(
            &mut decoder,
            region,
            1,
            &[0],
            &QueryContext::new("source-blocks", 10),
            8192,
        )
        .unwrap();
        let DecodingResult::U8(data) = result else {
            panic!("wrong type");
        };
        let expected = (70..73)
            .flat_map(|y| (71..74).map(move |x| y * 256 + x))
            .map(|n| values[n])
            .collect::<Vec<_>>();
        assert_eq!(data, expected);
        let ranges = reads.lock().unwrap();
        let touched = offsets
            .iter()
            .zip(&counts)
            .enumerate()
            .filter(|(_, (offset, count))| {
                ranges.iter().any(|(p, n)| {
                    *p < **offset + **count && *p + u64::try_from(*n).unwrap() > **offset
                })
            })
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        assert_eq!(
            touched,
            vec![8, 9],
            "metadata reads must not decode other strips"
        );
        assert!(ranges.iter().map(|(_, n)| n).sum::<usize>() < 8192);
    }
    #[test]
    fn cancellation_and_source_rectangle_budget_fail_before_output() {
        let mut bytes = Cursor::new(Vec::new());
        {
            let mut encoder = TiffEncoder::new(&mut bytes).unwrap();
            encoder
                .new_image::<Gray8>(16, 16)
                .unwrap()
                .write_data(&[7; 256])
                .unwrap();
        }
        let input = bytes.into_inner();
        let region = Region {
            x: 0,
            y: 0,
            width: 16,
            height: 16,
            step: 1,
        };
        let context = QueryContext::new("window-budget", 10);
        assert!(matches!(
            decode(
                &mut Decoder::new(Cursor::new(input.clone())).unwrap(),
                region,
                1,
                &[0],
                &context,
                16
            ),
            Err(StoreError::RasterLimitExceeded)
        ));
        context.cancellation.cancel();
        assert!(matches!(
            decode(
                &mut Decoder::new(Cursor::new(input)).unwrap(),
                region,
                1,
                &[0],
                &context,
                4096
            ),
            Err(StoreError::Cancelled)
        ));
    }
    #[test]
    fn large_tiled_window_reads_one_real_tile_and_preserves_two_dimensional_offsets() {
        let side = 4096_u32;
        let across = side / 16;
        let count = across * across;
        let ifd_end = 8 + 2 + 10 * 12 + 4;
        let offsets_at = ifd_end;
        let counts_at = offsets_at + count * 4;
        let data_at = counts_at + count * 4;
        let mut bytes = b"II".to_vec();
        bytes.extend(42_u16.to_le_bytes());
        bytes.extend(8_u32.to_le_bytes());
        bytes.extend(10_u16.to_le_bytes());
        for (tag, kind, n, value) in [
            (256_u16, 4_u16, 1_u32, side),
            (257, 4, 1, side),
            (258, 3, 1, 8),
            (259, 3, 1, 1),
            (262, 3, 1, 1),
            (277, 3, 1, 1),
            (322, 4, 1, 16),
            (323, 4, 1, 16),
            (324, 4, count, offsets_at),
            (325, 4, count, counts_at),
        ] {
            bytes.extend(tag.to_le_bytes());
            bytes.extend(kind.to_le_bytes());
            bytes.extend(n.to_le_bytes());
            bytes.extend(value.to_le_bytes());
        }
        bytes.extend(0_u32.to_le_bytes());
        for i in 0..count {
            bytes.extend((data_at + i * 256).to_le_bytes());
        }
        for _ in 0..count {
            bytes.extend(256_u32.to_le_bytes());
        }
        for cy in 0..across {
            for cx in 0..across {
                for y in 0..16_u32 {
                    for x in 0..16_u32 {
                        bytes.push(
                            u8::try_from(((cy * 16 + y) * side + cx * 16 + x) % 251).unwrap(),
                        );
                    }
                }
            }
        }
        let reads = Arc::new(Mutex::new(Vec::new()));
        let mut decoder = Decoder::new(Traced {
            inner: Cursor::new(bytes),
            reads: Arc::clone(&reads),
        })
        .unwrap();
        reads.lock().unwrap().clear();
        let result = decode(
            &mut decoder,
            Region {
                x: 71,
                y: 70,
                width: 3,
                height: 3,
                step: 1,
            },
            1,
            &[0],
            &QueryContext::new("tile-window", 10),
            4096,
        )
        .unwrap();
        let DecodingResult::U8(data) = result else {
            panic!("wrong type");
        };
        assert_eq!(
            data,
            (70..73)
                .flat_map(|y| (71..74).map(move |x| u8::try_from((y * side + x) % 251).unwrap()))
                .collect::<Vec<_>>()
        );
        let ranges = reads.lock().unwrap();
        let touched = (0..count)
            .filter(|i| {
                ranges.iter().any(|(p, n)| {
                    *p < u64::from(data_at + (i + 1) * 256)
                        && *p + u64::try_from(*n).unwrap() > u64::from(data_at + i * 256)
                })
            })
            .collect::<Vec<_>>();
        assert_eq!(touched, vec![4 * across + 4]);
        assert!(ranges.iter().map(|(_, n)| n).sum::<usize>() <= 512);
    }
}

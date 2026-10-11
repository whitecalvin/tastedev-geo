//! Thematic classification (`GeoServer`'s sldService): the values of one attribute are split into
//! classes — equal intervals, quantiles, natural breaks (Jenks), standard deviations or unique
//! values — and each class becomes an SLD rule with an OGC filter and a colour from a ramp.

use std::fmt::Write as _;

use crate::convert::{
    ConvertError, Graphic, Mark, Paint, RuleOut, Stroke, StyleDoc, Sym, parse_cql, write_sld,
};

/// Most classes a classification makes.
pub const MAX_CLASSES: usize = 64;
/// Values natural breaks look at (an evenly spaced sample of the sorted values beyond that).
const MAX_JENKS_VALUES: usize = 2_000;

/// How the values are split.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassMethod {
    EqualInterval,
    Quantile,
    NaturalBreaks,
    StandardDeviation,
    Unique,
}

impl ClassMethod {
    /// `GeoServer`'s method names (`equalInterval`, `quantile`, `jenks`, `standardDeviation`,
    /// `uniqueInterval`), case-insensitive.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text.to_ascii_lowercase().as_str() {
            "equalinterval" | "equal" => Some(Self::EqualInterval),
            "quantile" => Some(Self::Quantile),
            "jenks" | "naturalbreaks" => Some(Self::NaturalBreaks),
            "standarddeviation" | "stddev" => Some(Self::StandardDeviation),
            "uniqueinterval" | "unique" => Some(Self::Unique),
            _ => None,
        }
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::EqualInterval => "equalInterval",
            Self::Quantile => "quantile",
            Self::NaturalBreaks => "jenks",
            Self::StandardDeviation => "standardDeviation",
            Self::Unique => "uniqueInterval",
        }
    }
}

/// The colours of the classes, from the first class to the last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ramp {
    Red,
    Blue,
    Green,
    Gray,
    Jet,
    /// Distinct colours, for unique values.
    Random,
    Custom {
        start: String,
        end: String,
        mid: Option<String>,
    },
}

impl Ramp {
    /// A named ramp (`red`, `blue`, `green`, `gray`, `jet`, `random`).
    #[must_use]
    pub fn named(text: &str) -> Option<Self> {
        match text.to_ascii_lowercase().as_str() {
            "red" => Some(Self::Red),
            "blue" => Some(Self::Blue),
            "green" => Some(Self::Green),
            "gray" | "grey" => Some(Self::Gray),
            "jet" => Some(Self::Jet),
            "random" => Some(Self::Random),
            _ => None,
        }
    }

    fn stops(&self) -> Result<Vec<[u8; 3]>, ConvertError> {
        let hex = |text: &str| {
            crate::convert::color(text)
                .and_then(|color| {
                    let value = u32::from_str_radix(color.trim_start_matches('#'), 16).ok()?;
                    let [_, red, green, blue] = value.to_be_bytes();
                    Some([red, green, blue])
                })
                .ok_or_else(|| ConvertError::Syntax(format!("{text:?} is not a colour")))
        };
        Ok(match self {
            Self::Red => vec![[0xfe, 0xe5, 0xd9], [0xa5, 0x0f, 0x15]],
            Self::Blue => vec![[0xef, 0xf3, 0xff], [0x08, 0x51, 0x9c]],
            Self::Green => vec![[0xed, 0xf8, 0xe9], [0x00, 0x6d, 0x2c]],
            Self::Gray => vec![[0xf0, 0xf0, 0xf0], [0x25, 0x25, 0x25]],
            Self::Jet => vec![
                [0x00, 0x00, 0xff],
                [0x00, 0xff, 0xff],
                [0xff, 0xff, 0x00],
                [0xff, 0x00, 0x00],
            ],
            Self::Random => CATEGORICAL.to_vec(),
            Self::Custom { start, end, mid } => {
                let mut stops = vec![hex(start)?];
                if let Some(mid) = mid {
                    stops.push(hex(mid)?);
                }
                stops.push(hex(end)?);
                stops
            }
        })
    }

    /// `count` colours along the ramp (the categorical one repeats its colours).
    fn colors(&self, count: usize, reverse: bool) -> Result<Vec<String>, ConvertError> {
        let stops = self.stops()?;
        let mut colors = (0..count)
            .map(|index| {
                if matches!(self, Self::Random) {
                    return stops[index % stops.len()];
                }
                #[allow(clippy::cast_precision_loss, reason = "class counts are small")]
                let position = if count <= 1 {
                    0.0
                } else {
                    index as f64 / (count - 1) as f64
                };
                interpolate(&stops, position)
            })
            .map(|[red, green, blue]| format!("#{red:02x}{green:02x}{blue:02x}"))
            .collect::<Vec<_>>();
        if reverse {
            colors.reverse();
        }
        Ok(colors)
    }
}

const CATEGORICAL: [[u8; 3]; 10] = [
    [0x4e, 0x79, 0xa7],
    [0xf2, 0x8e, 0x2b],
    [0xe1, 0x57, 0x59],
    [0x76, 0xb7, 0xb2],
    [0x59, 0xa1, 0x4f],
    [0xed, 0xc9, 0x48],
    [0xb0, 0x7a, 0xa1],
    [0xff, 0x9d, 0xa7],
    [0x9c, 0x75, 0x5f],
    [0xba, 0xb0, 0xac],
];

/// The colour at `position` (0..=1) along evenly spaced `stops`.
fn interpolate(stops: &[[u8; 3]], position: f64) -> [u8; 3] {
    if stops.len() == 1 {
        return stops[0];
    }
    #[allow(clippy::cast_precision_loss, reason = "a handful of stops")]
    let scaled = position.clamp(0.0, 1.0) * (stops.len() - 1) as f64;
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "scaled is in 0..stops.len()"
    )]
    let index = (scaled.floor() as usize).min(stops.len() - 2);
    #[allow(clippy::cast_precision_loss, reason = "a handful of stops")]
    let fraction = scaled - index as f64;
    let mut out = [0_u8; 3];
    for channel in 0..3 {
        let from = f64::from(stops[index][channel]);
        let to = f64::from(stops[index + 1][channel]);
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "between two byte values"
        )]
        let value = (from + (to - from) * fraction).round().clamp(0.0, 255.0) as u8;
        out[channel] = value;
    }
    out
}

/// What a classified layer draws: points, lines or polygons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeometryKind {
    Point,
    Line,
    Polygon,
}

impl GeometryKind {
    /// From a `GeoJSON` geometry type.
    #[must_use]
    pub fn of_geojson(kind: &str) -> Option<Self> {
        match kind {
            "Point" | "MultiPoint" => Some(Self::Point),
            "LineString" | "MultiLineString" => Some(Self::Line),
            "Polygon" | "MultiPolygon" => Some(Self::Polygon),
            _ => None,
        }
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Point => "point",
            Self::Line => "line",
            Self::Polygon => "polygon",
        }
    }
}

/// One attribute value of a feature.
#[derive(Clone, Debug, PartialEq)]
pub enum ClassValue {
    Number(f64),
    Text(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassifyOptions {
    /// The style's name.
    pub name: String,
    pub attribute: String,
    pub method: ClassMethod,
    /// Classes wanted (unique values make one class per value).
    pub intervals: usize,
    pub ramp: Ramp,
    pub reverse: bool,
    pub geometry: GeometryKind,
}

/// One class: its title, CQL filter, colour and how many values fell in it.
#[derive(Clone, Debug, PartialEq)]
pub struct ClassRule {
    pub title: String,
    pub filter: String,
    pub color: String,
    pub count: usize,
    pub low: Option<f64>,
    pub high: Option<f64>,
    pub value: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Classification {
    pub rules: Vec<ClassRule>,
    pub sld: String,
}

/// A CQL attribute name in double quotes.
fn quoted(name: &str) -> Result<String, ConvertError> {
    if name.is_empty()
        || name.len() > 256
        || name.contains('"')
        || name.chars().any(char::is_control)
    {
        return Err(ConvertError::Syntax(format!(
            "unusable attribute name {name:?}"
        )));
    }
    Ok(format!("\"{name}\""))
}

/// A number written briefly: whole numbers without a fraction, others with up to 4 decimals.
fn short(number: f64) -> String {
    if number.fract() == 0.0 && number.abs() < 1e15 {
        return format!("{number:.0}");
    }
    let text = format!("{number:.4}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// Class bounds `b0 < b1 < … < bk` (`b0` the minimum, `bk` the maximum) for numeric methods.
fn bounds(sorted: &[f64], method: ClassMethod, classes: usize) -> Vec<f64> {
    let (minimum, maximum) = (sorted[0], sorted[sorted.len() - 1]);
    if classes <= 1 || minimum.total_cmp(&maximum).is_eq() {
        return vec![minimum, maximum];
    }
    let mut bounds = match method {
        ClassMethod::EqualInterval | ClassMethod::Unique => {
            #[allow(clippy::cast_precision_loss, reason = "class counts are small")]
            let step = (maximum - minimum) / classes as f64;
            #[allow(clippy::cast_precision_loss, reason = "class counts are small")]
            (0..=classes)
                .map(|index| minimum + step * index as f64)
                .collect::<Vec<_>>()
        }
        ClassMethod::Quantile => (0..=classes)
            .map(|index| sorted[(index * (sorted.len() - 1)) / classes])
            .collect(),
        ClassMethod::NaturalBreaks => jenks(sorted, classes),
        ClassMethod::StandardDeviation => {
            #[allow(clippy::cast_precision_loss, reason = "counts fit an f64")]
            let mean = sorted.iter().sum::<f64>() / sorted.len() as f64;
            #[allow(clippy::cast_precision_loss, reason = "counts fit an f64")]
            let deviation = (sorted
                .iter()
                .map(|value| (value - mean).powi(2))
                .sum::<f64>()
                / sorted.len() as f64)
                .sqrt();
            // Classes one deviation wide, centred on the mean; the outer classes are open.
            #[allow(clippy::cast_precision_loss, reason = "class counts are small")]
            let first = mean - deviation * classes as f64 / 2.0;
            #[allow(clippy::cast_precision_loss, reason = "class counts are small")]
            let mut bounds = (0..=classes)
                .map(|index| first + deviation * index as f64)
                .collect::<Vec<_>>();
            bounds[0] = minimum.min(bounds[1]);
            bounds[classes] = maximum.max(bounds[classes - 1]);
            bounds
        }
    };
    bounds[0] = minimum;
    let last = bounds.len() - 1;
    bounds[last] = maximum;
    bounds.dedup_by(|right, left| (*right - *left).abs() <= f64::EPSILON * left.abs().max(1.0));
    if bounds.len() < 2 {
        return vec![minimum, maximum];
    }
    bounds
}

/// Fisher–Jenks natural breaks over (a sample of) the sorted values.
fn jenks(sorted: &[f64], classes: usize) -> Vec<f64> {
    let data = if sorted.len() > MAX_JENKS_VALUES {
        (0..MAX_JENKS_VALUES)
            .map(|index| sorted[index * (sorted.len() - 1) / (MAX_JENKS_VALUES - 1)])
            .collect::<Vec<_>>()
    } else {
        sorted.to_vec()
    };
    let count = data.len();
    let classes = classes.min(count);
    // lower[i][j]: first index of the last class of the best split of the first i values into j.
    let mut lower = vec![vec![0_usize; classes + 1]; count + 1];
    let mut variance = vec![vec![f64::INFINITY; classes + 1]; count + 1];
    for class in 1..=classes {
        lower[1][class] = 1;
        variance[1][class] = 0.0;
    }
    for end in 2..=count {
        let (mut sum, mut squares, mut weight) = (0.0, 0.0, 0.0);
        let mut within = 0.0;
        for back in 1..=end {
            let start = end - back + 1;
            let value = data[start - 1];
            sum += value;
            squares += value * value;
            weight += 1.0;
            within = squares - sum * sum / weight;
            if start > 1 {
                for class in 2..=classes {
                    let candidate = within + variance[start - 1][class - 1];
                    if candidate < variance[end][class] {
                        lower[end][class] = start;
                        variance[end][class] = candidate;
                    }
                }
            }
        }
        lower[end][1] = 1;
        variance[end][1] = within;
    }
    let mut bounds = vec![0.0; classes + 1];
    bounds[classes] = data[count - 1];
    bounds[0] = data[0];
    let mut end = count;
    for class in (2..=classes).rev() {
        // The bound is the first value of the next class, so `>= low AND < high` keeps each class.
        let start = lower[end][class].max(2);
        bounds[class - 1] = data[start - 1];
        end = start - 1;
    }
    bounds
}

/// Splits `values` into classes and writes the SLD.
///
/// # Errors
/// Returns an error when no value suits the method, the attribute name is unusable, there are
/// too many unique values or a custom ramp colour is not a colour.
pub fn classify(
    values: &[ClassValue],
    options: &ClassifyOptions,
) -> Result<Classification, ConvertError> {
    let attribute = quoted(&options.attribute)?;
    let wanted = options.intervals.clamp(1, MAX_CLASSES);
    let rules = if options.method == ClassMethod::Unique {
        unique_rules(values, &attribute, &options.ramp, options.reverse)?
    } else {
        let mut numbers = values
            .iter()
            .filter_map(|value| match value {
                ClassValue::Number(number) if number.is_finite() => Some(*number),
                _ => None,
            })
            .collect::<Vec<_>>();
        if numbers.is_empty() {
            return Err(ConvertError::Unsupported(format!(
                "{} has no numeric values to classify",
                options.attribute
            )));
        }
        numbers.sort_by(f64::total_cmp);
        let bounds = bounds(&numbers, options.method, wanted);
        let classes = bounds.len() - 1;
        let colors = options.ramp.colors(classes, options.reverse)?;
        (0..classes)
            .map(|index| {
                let (low, high) = (bounds[index], bounds[index + 1]);
                let last = index + 1 == classes;
                let count = numbers
                    .iter()
                    .filter(|value| **value >= low && (**value < high || last && **value <= high))
                    .count();
                ClassRule {
                    title: if low.total_cmp(&high).is_eq() {
                        short(low)
                    } else {
                        format!("{} – {}", short(low), short(high))
                    },
                    filter: format!(
                        "{attribute} >= {low} AND {attribute} {} {high}",
                        if last { "<=" } else { "<" }
                    ),
                    color: colors[index].clone(),
                    count,
                    low: Some(low),
                    high: Some(high),
                    value: None,
                }
            })
            .collect()
    };
    let sld = write_sld(&StyleDoc {
        name: options.name.clone(),
        title: Some(format!("{} ({})", options.attribute, options.method.name())),
        abstract_text: None,
        feature_styles: vec![
            rules
                .iter()
                .enumerate()
                .map(|(index, rule)| {
                    Ok(RuleOut {
                        name: Some(format!("class-{}", index + 1)),
                        title: Some(rule.title.clone()),
                        filter: Some(parse_cql(&rule.filter)?),
                        symbolizers: vec![symbolizer(options.geometry, &rule.color)],
                        ..RuleOut::default()
                    })
                })
                .collect::<Result<Vec<_>, ConvertError>>()?,
        ],
    })?;
    Ok(Classification { rules, sld })
}

fn unique_rules(
    values: &[ClassValue],
    attribute: &str,
    ramp: &Ramp,
    reverse: bool,
) -> Result<Vec<ClassRule>, ConvertError> {
    let mut counts = std::collections::BTreeMap::<String, (Option<f64>, usize)>::new();
    for value in values {
        let (key, number) = match value {
            ClassValue::Number(number) if number.is_finite() => (short(*number), Some(*number)),
            ClassValue::Number(_) => continue,
            ClassValue::Text(text) => (text.clone(), None),
        };
        counts.entry(key).or_insert((number, 0)).1 += 1;
    }
    if counts.is_empty() {
        return Err(ConvertError::Unsupported("no values to classify".into()));
    }
    if counts.len() > MAX_CLASSES {
        return Err(ConvertError::TooComplex(format!(
            "{} unique values (at most {MAX_CLASSES})",
            counts.len()
        )));
    }
    let mut entries = counts.into_iter().collect::<Vec<_>>();
    // Numbers in numeric order, text in text order.
    entries.sort_by(|(left, (left_number, _)), (right, (right_number, _))| {
        match (left_number, right_number) {
            (Some(left), Some(right)) => left.total_cmp(right),
            _ => left.cmp(right),
        }
    });
    let colors = ramp.colors(entries.len(), reverse)?;
    Ok(entries
        .into_iter()
        .zip(colors)
        .map(|((key, (number, count)), color)| {
            let mut filter = String::new();
            match number {
                Some(number) => {
                    let _ = write!(filter, "{attribute} = {number}");
                }
                None => {
                    let _ = write!(filter, "{attribute} = '{}'", key.replace('\'', "''"));
                }
            }
            ClassRule {
                title: key.clone(),
                filter,
                color,
                count,
                low: number,
                high: number,
                value: Some(key),
            }
        })
        .collect())
}

fn symbolizer(geometry: GeometryKind, color: &str) -> Sym {
    let paint = Paint {
        color: Some(color.to_owned()),
        opacity: None,
        graphic: None,
    };
    let outline = |hex: &str, width: &str| Stroke {
        color: Some(hex.to_owned()),
        width: Some(width.to_owned()),
        ..Stroke::default()
    };
    match geometry {
        GeometryKind::Polygon => Sym::Polygon {
            geometry: None,
            fill: Some(paint),
            stroke: Some(outline("#666666", "0.5")),
        },
        GeometryKind::Line => Sym::Line {
            geometry: None,
            stroke: outline(color, "2"),
        },
        GeometryKind::Point => Sym::Point {
            geometry: None,
            graphic: Graphic {
                marks: vec![Mark {
                    shape: "circle".into(),
                    fill: Some(paint),
                    stroke: Some(outline("#333333", "0.5")),
                }],
                size: Some("8".into()),
                ..Graphic::default()
            },
        },
    }
}

/// The rules of a classification as `GeoServer`'s sldService writes them without `fullSLD`:
/// `<Rules><Rule>…</Rule>…</Rules>`.
#[must_use]
pub fn rules_xml(classification: &Classification) -> String {
    let body = classification
        .sld
        .split_once("<FeatureTypeStyle>")
        .and_then(|(_, rest)| rest.split_once("</FeatureTypeStyle>"))
        .map_or("", |(rules, _)| rules);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Rules xmlns=\"http://www.opengis.net/sld\" xmlns:ogc=\"http://www.opengis.net/ogc\">{body}</Rules>"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(method: ClassMethod, intervals: usize) -> ClassifyOptions {
        ClassifyOptions {
            name: "pop".into(),
            attribute: "population".into(),
            method,
            intervals,
            ramp: Ramp::Red,
            reverse: false,
            geometry: GeometryKind::Polygon,
        }
    }

    fn numbers(values: &[f64]) -> Vec<ClassValue> {
        values.iter().copied().map(ClassValue::Number).collect()
    }

    #[test]
    fn equal_intervals_and_quantiles_split_the_values() {
        let values = numbers(&[0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 100.0]);
        let equal = classify(&values, &options(ClassMethod::EqualInterval, 4)).unwrap();
        assert_eq!(
            equal
                .rules
                .iter()
                .map(|rule| rule.title.as_str())
                .collect::<Vec<_>>(),
            ["0 – 25", "25 – 50", "50 – 75", "75 – 100"]
        );
        assert_eq!(equal.rules.iter().map(|rule| rule.count).sum::<usize>(), 10);
        assert_eq!(equal.rules[0].color, "#fee5d9");
        assert_eq!(equal.rules[3].color, "#a50f15");
        assert_eq!(
            equal.rules[3].filter,
            "\"population\" >= 75 AND \"population\" <= 100"
        );
        assert!(equal.sld.contains("<ogc:PropertyIsGreaterThanOrEqualTo><ogc:PropertyName>population</ogc:PropertyName><ogc:Literal>25</ogc:Literal>"), "{}", equal.sld);
        assert!(equal.sld.contains(
            "<PolygonSymbolizer><Fill><CssParameter name=\"fill\">#fee5d9</CssParameter>"
        ));
        let quantile = classify(&values, &options(ClassMethod::Quantile, 2)).unwrap();
        assert_eq!(
            quantile
                .rules
                .iter()
                .map(|rule| rule.count)
                .collect::<Vec<_>>(),
            [4, 6]
        );
        let reversed = classify(
            &values,
            &ClassifyOptions {
                reverse: true,
                ..options(ClassMethod::EqualInterval, 4)
            },
        )
        .unwrap();
        assert_eq!(reversed.rules[0].color, "#a50f15");
    }

    #[test]
    fn natural_breaks_find_the_gaps() {
        let values = numbers(&[1.0, 2.0, 3.0, 50.0, 51.0, 52.0, 100.0, 101.0]);
        let jenks = classify(&values, &options(ClassMethod::NaturalBreaks, 3)).unwrap();
        assert_eq!(
            jenks
                .rules
                .iter()
                .map(|rule| rule.count)
                .collect::<Vec<_>>(),
            [3, 3, 2],
            "{:?}",
            jenks.rules
        );
        let deviation = classify(&values, &options(ClassMethod::StandardDeviation, 4)).unwrap();
        assert_eq!(
            deviation.rules.iter().map(|rule| rule.count).sum::<usize>(),
            8
        );
    }

    #[test]
    fn unique_values_get_one_rule_each() {
        let values = vec![
            ClassValue::Text("road".into()),
            ClassValue::Text("rail".into()),
            ClassValue::Text("road".into()),
            ClassValue::Text("it's".into()),
        ];
        let unique = classify(
            &values,
            &ClassifyOptions {
                ramp: Ramp::Random,
                geometry: GeometryKind::Line,
                ..options(ClassMethod::Unique, 5)
            },
        )
        .unwrap();
        assert_eq!(
            unique
                .rules
                .iter()
                .map(|rule| (rule.title.as_str(), rule.count))
                .collect::<Vec<_>>(),
            [("it's", 1), ("rail", 1), ("road", 2)]
        );
        assert_eq!(unique.rules[0].filter, "\"population\" = 'it''s'");
        assert!(unique.sld.contains(
            "<LineSymbolizer><Stroke><CssParameter name=\"stroke\">#4e79a7</CssParameter>"
        ));
        assert!(rules_xml(&unique).starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?><Rules"));
        let many = (0..100)
            .map(|index| ClassValue::Text(index.to_string()))
            .collect::<Vec<_>>();
        assert!(classify(&many, &options(ClassMethod::Unique, 5)).is_err());
    }

    #[test]
    fn custom_ramps_points_and_edge_cases() {
        let values = numbers(&[5.0, 5.0, 5.0]);
        let single = classify(
            &values,
            &ClassifyOptions {
                ramp: Ramp::Custom {
                    start: "#000000".into(),
                    end: "#ffffff".into(),
                    mid: Some("#ff0000".into()),
                },
                geometry: GeometryKind::Point,
                ..options(ClassMethod::EqualInterval, 5)
            },
        )
        .unwrap();
        assert_eq!(single.rules.len(), 1);
        assert_eq!(single.rules[0].title, "5");
        assert!(single.sld.contains("<WellKnownName>circle</WellKnownName>"));
        let colors = Ramp::Custom {
            start: "#000000".into(),
            end: "#ffffff".into(),
            mid: Some("#ff0000".into()),
        }
        .colors(3, false)
        .unwrap();
        assert_eq!(colors, ["#000000", "#ff0000", "#ffffff"]);
        assert!(
            classify(
                &[ClassValue::Text("x".into())],
                &options(ClassMethod::Quantile, 3)
            )
            .is_err()
        );
        assert!(
            Ramp::Custom {
                start: "nope".into(),
                end: "#fff".into(),
                mid: None
            }
            .colors(2, false)
            .is_err()
        );
        assert_eq!(
            ClassMethod::parse("Jenks"),
            Some(ClassMethod::NaturalBreaks)
        );
    }
}

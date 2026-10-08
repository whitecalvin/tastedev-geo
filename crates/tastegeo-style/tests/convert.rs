//! `GeoServer` CSS and YSLD styles become SLD the renderer reads.

use tastegeo_style::{
    ConvertError, ParseLimits, StyleParameter, SymbolizerKind, css_to_sld, parse_sld, ysld_to_sld,
};

fn kinds(rule: &tastegeo_style::Rule) -> Vec<SymbolizerKind> {
    rule.symbolizers
        .iter()
        .map(|symbolizer| symbolizer.kind)
        .collect()
}

fn has(rule: &tastegeo_style::Rule, wanted: &StyleParameter) -> bool {
    rule.symbolizers
        .iter()
        .any(|symbolizer| symbolizer.parameters.contains(wanted))
}

fn color(hex: &str) -> tastegeo_style::Color {
    let channel = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).unwrap();
    tastegeo_style::Color {
        red: channel(0),
        green: channel(2),
        blue: channel(4),
    }
}

#[test]
fn ysld_rules_filters_scales_and_text_become_sld() {
    let converted = ysld_to_sld(
        "roads",
        r"
title: Roads
feature-styles:
- rules:
  - name: highway
    filter: ${type = 'highway'}
    scale: [min, 50000]
    symbolizers:
    - line:
        stroke-color: '#ff0000'
        stroke-width: 3
        stroke-dasharray: [4, 2]
  - else: true
    symbolizers:
    - line: {stroke-color: 0x333333, stroke-width: 1}
- rules:
  - symbolizers:
    - text:
        label: ${name}
        font-family: Arial
        font-size: 12
        fill-color: black
        halo: {radius: 2, fill-color: white}
        placement: {type: line}
        x-followLine: true
",
    )
    .unwrap();
    assert!(converted.warnings.is_empty(), "{:?}", converted.warnings);
    assert!(converted.sld.contains("<Title>Roads</Title>"));
    assert!(
        converted
            .sld
            .contains("<VendorOption name=\"followLine\">true</VendorOption>")
    );
    assert!(converted.sld.contains("<LinePlacement>"));
    let style = parse_sld(converted.sld.as_bytes(), ParseLimits::default()).unwrap();
    assert_eq!(style.rules.len(), 3);
    let highway = &style.rules[0];
    assert_eq!(highway.name.as_deref(), Some("highway"));
    assert!(highway.filter.is_some());
    assert_eq!(
        (highway.min_scale, highway.max_scale),
        (None, Some(50_000.0))
    );
    assert!(has(highway, &StyleParameter::StrokeColor(color("ff0000"))));
    assert!(has(highway, &StyleParameter::StrokeWidth(3.0)));
    assert!(has(
        highway,
        &StyleParameter::StrokeDashArray(vec![4.0, 2.0])
    ));
    assert!(style.rules[1].else_filter);
    assert!(has(
        &style.rules[1],
        &StyleParameter::StrokeColor(color("333333"))
    ));
    assert_eq!(kinds(&style.rules[2]), [SymbolizerKind::Text]);
}

#[test]
fn ysld_shortcuts_merges_zoom_points_and_rasters() {
    let converted = ysld_to_sld(
        "places",
        r"
define: &base {fill-color: '#00ff00', stroke-color: black}
rules:
- zoom: [10, max]
  symbolizers:
  - point:
      size: 8
      symbols:
      - mark:
          <<: *base
          shape: circle
  - polygon:
      <<: *base
      fill-opacity: 0.5
      fill-graphic: {}
",
    )
    .unwrap();
    assert_eq!(
        converted.warnings,
        [
            "unknown YSLD key \"define\" was ignored",
            "fill-graphic without a mark symbol was left out"
        ]
    );
    let style = parse_sld(converted.sld.as_bytes(), ParseLimits::default()).unwrap();
    let rule = &style.rules[0];
    // Zoom 10 of WebMercatorQuad is about 1:546 000.
    assert!(
        rule.max_scale
            .is_some_and(|scale| (700_000.0..800_000.0).contains(&scale))
    );
    assert_eq!(rule.min_scale, None);
    assert_eq!(
        kinds(rule),
        [SymbolizerKind::Point, SymbolizerKind::Polygon]
    );
    assert!(has(rule, &StyleParameter::WellKnownName("circle".into())));
    assert!(has(rule, &StyleParameter::FillColor(color("00ff00"))));
    assert!(has(rule, &StyleParameter::FillOpacity(0.5)));

    let raster = ysld_to_sld(
        "dem",
        r"
symbolizers:
- raster:
    opacity: 0.8
    color-map:
      type: ramp
      entries:
      - ['#000000', 1, 0, low]
      - ['#ffffff', 1, 100, high]
    contrast-enhancement: {mode: normalize}
",
    )
    .unwrap();
    let style = parse_sld(raster.sld.as_bytes(), ParseLimits::default()).unwrap();
    assert_eq!(kinds(&style.rules[0]), [SymbolizerKind::Raster]);
    assert_eq!(
        style.rules[0].symbolizers[0]
            .parameters
            .iter()
            .filter(|parameter| matches!(parameter, StyleParameter::ColorMapEntry(_)))
            .count(),
        2
    );
}

#[test]
fn css_cascade_merges_overlapping_rules_per_scale_range() {
    let converted = css_to_sld(
        "roads",
        r"
/* @title Every road */
* { stroke: black; stroke-width: 1; }
[type = 'highway'] { stroke: red; stroke-width: 3; }
[type = 'road'] { stroke: gray; }
[@scale < 10000] { label: [name]; font-fill: black; font-size: 10px; }
",
    )
    .unwrap();
    assert!(converted.warnings.is_empty(), "{:?}", converted.warnings);
    let style = parse_sld(converted.sld.as_bytes(), ParseLimits::default()).unwrap();
    // Below 1:10 000 and above it: plain, highway and road — highway and road never together.
    assert_eq!(style.rules.len(), 6, "{}", converted.sld);
    let near = style
        .rules
        .iter()
        .filter(|rule| rule.max_scale == Some(10_000.0))
        .collect::<Vec<_>>();
    assert_eq!(near.len(), 3);
    assert!(
        near.iter()
            .all(|rule| kinds(rule) == [SymbolizerKind::Line, SymbolizerKind::Text])
    );
    let far = style
        .rules
        .iter()
        .filter(|rule| rule.min_scale == Some(10_000.0))
        .collect::<Vec<_>>();
    assert_eq!(far.len(), 3);
    let highway = far
        .iter()
        .find(|rule| has(rule, &StyleParameter::StrokeColor(color("ff0000"))))
        .unwrap();
    assert!(has(highway, &StyleParameter::StrokeWidth(3.0)));
    let road = far
        .iter()
        .find(|rule| has(rule, &StyleParameter::StrokeColor(color("808080"))))
        .unwrap();
    // The road keeps the width of the `*` rule.
    assert!(has(road, &StyleParameter::StrokeWidth(1.0)));
    assert!(converted.sld.contains("<ogc:Not>"));
    assert!(converted.sld.contains("<Title>Every road</Title>"));
}

#[test]
fn css_marks_flat_mode_rasters_and_reports() {
    let converted = css_to_sld(
        "places",
        r"
places [@sd > 1000] { mark: symbol('circle'); mark-size: 6; }
:mark { fill: red; stroke: white; }
[kind = 'park'] { fill: #0a0; fill-opacity: 0.4; }
[kind = 'lake'] { fill: symbol(shape://slash); }
",
    )
    .unwrap();
    // `fill: symbol(...)` becomes a GraphicFill pattern of that mark.
    assert!(converted.warnings.is_empty(), "{:?}", converted.warnings);
    assert!(
        converted
            .sld
            .contains("<GraphicFill><Graphic><Mark><WellKnownName>shape://slash</WellKnownName>"),
        "{}",
        converted.sld
    );
    let style = parse_sld(converted.sld.as_bytes(), ParseLimits::default()).unwrap();
    let marked = style
        .rules
        .iter()
        .find(|rule| kinds(rule).contains(&SymbolizerKind::Point))
        .unwrap();
    assert_eq!(marked.min_scale, Some(1000.0));
    assert!(has(marked, &StyleParameter::WellKnownName("circle".into())));
    assert!(has(marked, &StyleParameter::FillColor(color("ff0000"))));
    assert!(has(marked, &StyleParameter::Size(6.0)));
    assert!(
        style
            .rules
            .iter()
            .any(|rule| has(rule, &StyleParameter::FillColor(color("00aa00"))))
    );

    let flat = css_to_sld(
        "flat",
        r"
@mode 'Flat';
@styleTitle 'Flat roads';
[type = 'a'] { stroke: blue; }
[type = 'b'] { stroke: green, white; stroke-width: 4, 2; }
",
    )
    .unwrap();
    let style = parse_sld(flat.sld.as_bytes(), ParseLimits::default()).unwrap();
    assert_eq!(style.rules.len(), 2);
    assert_eq!(
        kinds(&style.rules[1]),
        [SymbolizerKind::Line, SymbolizerKind::Line]
    );
    assert!(has(&style.rules[1], &StyleParameter::StrokeWidth(2.0)));
    assert!(flat.sld.contains("<Title>Flat roads</Title>"));

    let raster = css_to_sld(
        "dem",
        "* { raster-channels: auto; raster-color-map: color-map-entry(black, 0) color-map-entry(#ffffff, 100, 0.5, 'top'); raster-opacity: 0.7; }",
    )
    .unwrap();
    let style = parse_sld(raster.sld.as_bytes(), ParseLimits::default()).unwrap();
    assert_eq!(kinds(&style.rules[0]), [SymbolizerKind::Raster]);

    assert!(matches!(
        css_to_sld("broken", "* { stroke: red;"),
        Err(ConvertError::Syntax(_))
    ));
    assert!(matches!(
        ysld_to_sld("broken", "rules: [\n"),
        Err(ConvertError::Syntax(_))
    ));
    assert!(matches!(
        css_to_sld("empty", "* { }"),
        Err(ConvertError::Unsupported(_))
    ));
}

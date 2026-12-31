//! The line the service writes to the server's log when the display
//! tells it what it is and has, so that the capabilities of real devices
//! can be seen. It holds what the display measured of its generic font
//! families, never a list of the fonts a device has installed.

use std::fmt::Write;

use viewwire_sdk::Capabilities;

/// One line that describes `capabilities`, such as
/// `features keys, fixed-pitch-text; screen pixels per logical pixel 2;
/// screen density unknown; monospace advance 0.600 ascent 0.930 descent
/// 0.240 line 1.170 em`.
pub fn describe(capabilities: &Capabilities) -> String {
    let mut line = format!(
        "features {}; screen pixels per logical pixel {}; ",
        if capabilities.features.is_empty() {
            "none".to_owned()
        } else {
            capabilities.features.join(", ")
        },
        capabilities.screen_pixels_per_logical_pixel,
    );
    match capabilities.screen_pixels_per_inch {
        Some(ppi) => write!(line, "screen density {ppi} ppi").unwrap(),
        None => line.push_str("screen density unknown"),
    }
    for font in &capabilities.fonts {
        write!(
            line,
            "; {} advance {:.3} ascent {:.3} descent {:.3} line {:.3} em",
            font.family, font.zero_advance, font.ascent, font.descent, font.line_height,
        )
        .unwrap();
    }
    line
}

#[cfg(test)]
mod tests {
    use viewwire_sdk::{FontMetrics, feature};

    use super::*;

    #[test]
    fn a_web_display_is_described_in_one_line() {
        let capabilities = Capabilities {
            features: vec![feature::KEYS.into(), feature::FIXED_PITCH_TEXT.into()],
            screen_pixels_per_logical_pixel: 2.0,
            screen_pixels_per_inch: None,
            fonts: vec![FontMetrics {
                family: "monospace".into(),
                zero_advance: 0.6,
                ascent: 0.93,
                descent: 0.24,
                line_height: 1.17,
            }],
            shortcut_modifier: Default::default(),
            time_zone: None,
            locale: None,
            first_day_of_week: None,
            hour_cycle: None,
            tap_slop: None,
            touch_tap_slop: None,
        };
        assert_eq!(
            describe(&capabilities),
            "features keys, fixed-pitch-text; screen pixels per logical pixel 2; screen density unknown; \
             monospace advance 0.600 ascent 0.930 descent 0.240 line 1.170 em"
        );
    }

    #[test]
    fn a_known_density_and_no_features_are_described() {
        let capabilities = Capabilities {
            features: vec![],
            screen_pixels_per_logical_pixel: 1.5,
            screen_pixels_per_inch: Some(326.0),
            fonts: vec![],
            shortcut_modifier: Default::default(),
            time_zone: None,
            locale: None,
            first_day_of_week: None,
            hour_cycle: None,
            tap_slop: None,
            touch_tap_slop: None,
        };
        assert_eq!(
            describe(&capabilities),
            "features none; screen pixels per logical pixel 1.5; screen density 326 ppi"
        );
    }
}

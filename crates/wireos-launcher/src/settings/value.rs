//! A setting's value: whether a declaration admits one that is set, and
//! what an app reads from one that is stored.
//!
//! The two differ on purpose. A value that is set must be one the
//! declaration admits as it is, or it is refused. A value that is read
//! was set under the declaration of some earlier version of the app, and
//! is reconciled with the declaration of this one: a number is brought
//! into the new bounds, and anything else the declaration no longer
//! admits reads as the default. The stored value itself is never
//! changed by reading, so that going back to the earlier version
//! restores it.

use serde_json::{Number, Value};

use super::declaration::{Kind, MAX_STRING_LENGTH, Setting};

/// How far from a whole number of steps a number that is set may be, as
/// a fraction of the step, for numbers such as 0.1 that binary floating
/// point does not hold exactly.
const STEP_TOLERANCE: f64 = 1e-9;

/// Whether `text` may be a string value or a title: no control
/// character, which includes the newline, and no line or paragraph
/// separator, so that no value can begin a line of its own in a file an
/// adapter writes.
pub fn string_ok(text: &str) -> bool {
    !text
        .chars()
        .any(|character| character.is_control() || matches!(character, '\u{2028}' | '\u{2029}'))
}

/// `number` as a JSON number, a whole one if `integer`.
fn number_value(number: f64, integer: bool) -> Value {
    if integer {
        // Within ±2^53, which every bound is.
        Value::from(number as i64)
    } else {
        Number::from_f64(number).map_or(Value::Null, Value::Number)
    }
}

/// The value `value` as setting `setting` holds it, if the declaration
/// admits it: of the setting's type and within its bounds. A number that
/// is within [`STEP_TOLERANCE`] of a step is taken as that step.
pub fn admit(setting: &Setting, value: &Value) -> Result<Value, String> {
    match (&setting.kind, value) {
        (Kind::Boolean, Value::Bool(_)) => Ok(value.clone()),
        (Kind::Boolean, _) => Err("not a boolean".to_owned()),
        (
            Kind::Number {
                integer,
                minimum,
                maximum,
                step,
            },
            Value::Number(number),
        ) => {
            if *integer && !(number.is_i64() || number.is_u64()) {
                return Err("not a whole number".to_owned());
            }
            let Some(number) = number.as_f64() else {
                return Err("not a number".to_owned());
            };
            if minimum.is_some_and(|minimum| number < minimum) {
                return Err("less than the minimum".to_owned());
            }
            if maximum.is_some_and(|maximum| number > maximum) {
                return Err("more than the maximum".to_owned());
            }
            if let Some(step) = step {
                let base = minimum.unwrap_or(0.0);
                let steps = (number - base) / step;
                if (steps - steps.round()).abs() > STEP_TOLERANCE {
                    return Err("not a whole number of steps".to_owned());
                }
                return Ok(number_value(base + steps.round() * step, *integer));
            }
            Ok(number_value(number, *integer))
        }
        (Kind::Number { integer: true, .. }, _) => Err("not a whole number".to_owned()),
        (Kind::Number { .. }, _) => Err("not a number".to_owned()),
        (Kind::Text { max_length }, Value::String(text)) => {
            if text.len() > MAX_STRING_LENGTH {
                return Err(format!("longer than {MAX_STRING_LENGTH} bytes"));
            }
            if !string_ok(text) {
                return Err("it has a control character".to_owned());
            }
            if max_length.is_some_and(|most| text.chars().count() > most) {
                return Err("longer than its maxLength".to_owned());
            }
            Ok(value.clone())
        }
        (Kind::Choice { values, .. }, Value::String(text)) => {
            if values.contains(text) {
                Ok(value.clone())
            } else {
                Err("not one of the choices".to_owned())
            }
        }
        (Kind::Text { .. } | Kind::Choice { .. }, _) => Err("not a string".to_owned()),
    }
}

/// What an app reads for `setting` with `stored`, the value the user set,
/// if any, under this or another declaration of the setting:
///
/// - none: the default;
/// - a number of the setting's type: clamped into its bounds and moved to
///   the nearest step;
/// - anything else the declaration admits: the value;
/// - anything it does not, such as a string longer than a new maxLength,
///   a choice that was taken away, or a value of another type: the
///   default.
pub fn read(setting: &Setting, stored: Option<&Value>) -> Value {
    let Some(stored) = stored else {
        return setting.default.clone();
    };
    if let (
        Kind::Number {
            integer,
            minimum,
            maximum,
            step,
        },
        Value::Number(number),
    ) = (&setting.kind, stored)
    {
        if *integer && !(number.is_i64() || number.is_u64()) {
            return setting.default.clone();
        }
        let Some(number) = number.as_f64() else {
            return setting.default.clone();
        };
        return number_value(fit(number, *minimum, *maximum, *step), *integer);
    }
    admit(setting, stored).unwrap_or_else(|_| setting.default.clone())
}

/// Whether `stored` is what [`read`] gives the app, reconciled, and not
/// the default in its place: a number of the setting's type, or a value
/// the declaration admits.
pub fn counts(setting: &Setting, stored: &Value) -> bool {
    match (&setting.kind, stored) {
        (Kind::Number { integer: true, .. }, Value::Number(number)) => {
            number.is_i64() || number.is_u64()
        }
        (Kind::Number { .. }, Value::Number(_)) => true,
        _ => admit(setting, stored).is_ok(),
    }
}

/// `number` brought within `minimum` and `maximum`, and to the nearest
/// whole number of `step`s from the minimum, or from zero, that is
/// within them. If no step is within them, the minimum.
fn fit(number: f64, minimum: Option<f64>, maximum: Option<f64>, step: Option<f64>) -> f64 {
    let clamp = |number: f64| {
        let number = minimum.map_or(number, |minimum| number.max(minimum));
        maximum.map_or(number, |maximum| number.min(maximum))
    };
    let number = clamp(number);
    let Some(step) = step else {
        return number;
    };
    let base = minimum.unwrap_or(0.0);
    let mut stepped = base + ((number - base) / step).round() * step;
    if maximum.is_some_and(|maximum| stepped > maximum) {
        stepped -= step;
    }
    if minimum.is_some_and(|minimum| stepped < minimum) {
        stepped = minimum.unwrap_or(stepped);
    }
    clamp(stepped)
}

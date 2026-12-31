// What the Settings app shows of a setting's value, and what a control
// makes of what the user does: nothing here draws.

import type { SettingInfo, SettingValue } from "wireos";

/** How many steps − and + take across a number's range when it has no
 * step of its own: picked so that a step is fine enough for a slider and
 * a hundredth reads plainly, as a percent does. */
const STEPS_IN_RANGE = 100;
/** The decimals a stepped value is rounded to: more than any step a
 * declaration gives needs, and fewer than the 15 that a 64-bit float
 * holds exactly, so that what is off by the binary rounding goes. */
const EXACT_DECIMALS = 10;

/** The step a number moves by with − and +: its own, or 1 for an
 * integer, or a hundredth of its range. */
export function stepOf(setting: SettingInfo): number {
  if (setting.step !== undefined) {
    return setting.step;
  }
  if (
    setting.type === "number" &&
    setting.minimum !== undefined &&
    setting.maximum !== undefined &&
    setting.maximum > setting.minimum
  ) {
    return (setting.maximum - setting.minimum) / STEPS_IN_RANGE;
  }
  return 1;
}

/** `value` within the setting's bounds, on a whole number of steps from
 * its minimum, or from zero. */
export function fit(setting: SettingInfo, value: number): number {
  const step = stepOf(setting);
  const base = setting.minimum ?? 0;
  let stepped = base + Math.round((value - base) / step) * step;
  if (setting.maximum !== undefined && stepped > setting.maximum) {
    stepped -= step;
  }
  if (setting.minimum !== undefined && stepped < setting.minimum) {
    stepped = setting.minimum;
  }
  // Steps of a tenth are not exact in binary: round off what is not.
  return Number(stepped.toFixed(EXACT_DECIMALS));
}

/** The number one step from the setting's value, up or down, or
 * undefined at the bound. */
export function stepped(setting: SettingInfo, up: boolean): number | undefined {
  const value = Number(setting.value);
  const next = fit(setting, value + (up ? 1 : -1) * stepOf(setting));
  return next === value ? undefined : next;
}

/** Where the setting's value is between its bounds, from 0 to 1, for a
 * slider; undefined without both bounds. */
export function fraction(setting: SettingInfo): number | undefined {
  const { minimum, maximum } = setting;
  if (minimum === undefined || maximum === undefined || maximum <= minimum) {
    return undefined;
  }
  return (Number(setting.value) - minimum) / (maximum - minimum);
}

/** The value at `fraction` of the way between the setting's bounds. */
export function atFraction(setting: SettingInfo, at: number): number {
  const minimum = setting.minimum ?? 0;
  const maximum = setting.maximum ?? minimum;
  return fit(
    setting,
    minimum + Math.min(Math.max(at, 0), 1) * (maximum - minimum),
  );
}

/** How `value` of `setting` is shown: a choice by its title, "" by the
 * title the setting gives it, a number as it is. */
export function shown(setting: SettingInfo, value: SettingValue): string {
  if (typeof value === "boolean") {
    return value ? "On" : "Off";
  }
  if (typeof value === "number") {
    return String(value);
  }
  const index = setting.enum?.indexOf(value) ?? -1;
  if (index >= 0) {
    return setting.enumTitles?.[index] ?? value;
  }
  if (value === "" && setting.choiceCount !== undefined) {
    return setting.enumDefaultTitle ?? "None";
  }
  return value;
}

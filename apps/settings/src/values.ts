// What the Settings app shows of a setting's value, and what a control
// makes of what the user does: nothing here draws.

import type { SettingInfo, SettingValue } from "wireos";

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
    return (setting.maximum - setting.minimum) / 100;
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
  return Number(stepped.toFixed(10));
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

/** What a masked field shows for each character of a secret. */
export const MASK = "\u2022";

/** `secret` as a masked field shows it: a mark for each character, so
 * that the secret itself is never in the view, nor on the display. */
export function masked(secret: string): string {
  return MASK.repeat([...secret].length);
}

/** The secret after an edit of a masked field whose secret was
 * `before`: `shown` is the field's text as the display sent it, in which
 * each mark stands for a character of `before`, in order, and anything
 * else was typed or pasted. A deletion is taken from the end. */
export function unmasked(before: string, shown: string): string {
  const old = [...before];
  let at = 0;
  let secret = "";
  for (const character of shown) {
    if (character !== MASK) {
      secret += character;
    } else if (at < old.length) {
      secret += old[at];
      at += 1;
    }
  }
  return secret;
}

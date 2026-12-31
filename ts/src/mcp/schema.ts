// The JSON Schemas of MCP tools, as far as an app's tools need them, and
// a validator for the arguments a client sends against them.
//
// A tool's `inputSchema` is JSON Schema (2020-12). Only a subset is
// supported, so that every schema an app writes is one this validator
// checks in full: what a client sends is untrusted, and a keyword that
// was written but not checked would be a hole.

/** A schema of the supported subset. */
export type Schema =
  ObjectSchema | StringSchema | NumberSchema | BooleanSchema | ArraySchema;

interface Described {
  readonly description?: string;
}

export interface ObjectSchema extends Described {
  readonly type: "object";
  readonly properties?: Readonly<Record<string, Schema>>;
  readonly required?: readonly string[];
  /** Whether properties that are not listed are let through; false if
   * left out, which is stricter than JSON Schema's default. The schema
   * sent to a client says so explicitly. */
  readonly additionalProperties?: boolean;
}

/** Formats that are checked. */
export type StringFormat = "date-time" | "date" | "uuid";

export interface StringSchema extends Described {
  readonly type: "string";
  readonly enum?: readonly string[];
  readonly minLength?: number;
  readonly maxLength?: number;
  readonly format?: StringFormat;
}

export interface NumberSchema extends Described {
  readonly type: "number" | "integer";
  readonly minimum?: number;
  readonly maximum?: number;
}

export interface BooleanSchema extends Described {
  readonly type: "boolean";
}

export interface ArraySchema extends Described {
  readonly type: "array";
  readonly items: Schema;
  readonly minItems?: number;
  readonly maxItems?: number;
}

/** The longest string a schema lets through when it names no
 * `maxLength`, in UTF-16 units, so that no argument is unbounded. */
export const DEFAULT_MAX_LENGTH = 16 * 1024;
/** The most items of an array whose schema names no `maxItems`. */
export const DEFAULT_MAX_ITEMS = 1024;

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const DATE = /^(\d{4})-(\d{2})-(\d{2})$/;
const DATE_TIME =
  /^(\d{4})-(\d{2})-(\d{2})[Tt](\d{2}):(\d{2}):(\d{2})(\.\d{1,9})?(?:[Zz]|[+-](\d{2}):(\d{2}))$/;

/** Whether year, month, and day name a day of the calendar. */
function isDay(year: number, month: number, day: number): boolean {
  if (month < 1 || month > 12 || day < 1) {
    return false;
  }
  // Not Date.UTC, which reads the years 0 to 99 as 1900 to 1999.
  const last = new Date(0);
  last.setUTCFullYear(year, month, 0);
  return day <= last.getUTCDate();
}

function hasFormat(value: string, format: StringFormat): boolean {
  switch (format) {
    case "uuid":
      return UUID.test(value);
    case "date": {
      const match = DATE.exec(value);
      return match !== null && isDay(+match[1]!, +match[2]!, +match[3]!);
    }
    case "date-time": {
      const match = DATE_TIME.exec(value);
      // A leap second, which RFC 3339 allows, is refused: JavaScript's
      // time has none, and reads one as no time at all.
      return (
        match !== null &&
        isDay(+match[1]!, +match[2]!, +match[3]!) &&
        +match[4]! < 24 &&
        +match[5]! < 60 &&
        +match[6]! < 60 &&
        +(match[8] ?? 0) < 24 &&
        +(match[9] ?? 0) < 60 &&
        Number.isFinite(Date.parse(value))
      );
    }
  }
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/**
 * What is wrong with `value` against `schema`, or `undefined`. The
 * answer names where, as a path such as `/start`, and what, and never
 * quotes the value, so that it can be logged and shown to a model.
 */
export function invalid(
  schema: Schema,
  value: unknown,
  path = "",
): string | undefined {
  const at = path === "" ? "/" : path;
  switch (schema.type) {
    case "object": {
      if (!isObject(value)) {
        return `${at} must be an object`;
      }
      const properties = schema.properties ?? {};
      for (const name of schema.required ?? []) {
        if (!Object.hasOwn(value, name)) {
          return `${path}/${name} is required`;
        }
      }
      for (const [name, item] of Object.entries(value)) {
        const property = Object.hasOwn(properties, name)
          ? properties[name]
          : undefined;
        if (property === undefined) {
          if (schema.additionalProperties !== true) {
            return `${path}/${name} is not a known property`;
          }
          continue;
        }
        const wrong = invalid(property, item, `${path}/${name}`);
        if (wrong !== undefined) {
          return wrong;
        }
      }
      return undefined;
    }
    case "string": {
      if (typeof value !== "string") {
        return `${at} must be a string`;
      }
      if (value.length < (schema.minLength ?? 0)) {
        return `${at} is too short`;
      }
      if (value.length > (schema.maxLength ?? DEFAULT_MAX_LENGTH)) {
        return `${at} is too long`;
      }
      if (schema.enum !== undefined && !schema.enum.includes(value)) {
        return `${at} must be one of ${schema.enum.join(", ")}`;
      }
      if (schema.format !== undefined && !hasFormat(value, schema.format)) {
        return `${at} must be a ${schema.format}`;
      }
      return undefined;
    }
    case "number":
    case "integer": {
      if (typeof value !== "number" || !Number.isFinite(value)) {
        return `${at} must be a number`;
      }
      if (schema.type === "integer" && !Number.isSafeInteger(value)) {
        return `${at} must be an integer`;
      }
      if (schema.minimum !== undefined && value < schema.minimum) {
        return `${at} must be at least ${schema.minimum}`;
      }
      if (schema.maximum !== undefined && value > schema.maximum) {
        return `${at} must be at most ${schema.maximum}`;
      }
      return undefined;
    }
    case "boolean":
      return typeof value === "boolean" ? undefined : `${at} must be a boolean`;
    case "array": {
      if (!Array.isArray(value)) {
        return `${at} must be an array`;
      }
      if (value.length < (schema.minItems ?? 0)) {
        return `${at} has too few items`;
      }
      if (value.length > (schema.maxItems ?? DEFAULT_MAX_ITEMS)) {
        return `${at} has too many items`;
      }
      for (const [index, item] of value.entries()) {
        const wrong = invalid(schema.items, item, `${path}/${index}`);
        if (wrong !== undefined) {
          return wrong;
        }
      }
      return undefined;
    }
  }
}

/** `schema` as it is sent to a client: an object's
 * `additionalProperties` said explicitly, since the default here is
 * the opposite of JSON Schema's. */
export function published(schema: Schema): Schema {
  switch (schema.type) {
    case "object": {
      const properties =
        schema.properties === undefined
          ? undefined
          : Object.fromEntries(
              Object.entries(schema.properties).map(([name, property]) => [
                name,
                published(property),
              ]),
            );
      return {
        ...schema,
        ...(properties === undefined ? {} : { properties }),
        additionalProperties: schema.additionalProperties ?? false,
      };
    }
    case "array":
      return { ...schema, items: published(schema.items) };
    default:
      return schema;
  }
}

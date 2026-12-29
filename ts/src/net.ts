// The area `net` of the system channel: the internet, for an app that
// has no network of its own, as an app a model generated has not
// (WireOS's design decision 35). The launcher service fetches on the
// app's behalf, over HTTPS only, from public addresses only, after the
// user has allowed the host once; a picture comes back as a path on
// the WireOS server, which `Image` and `backgroundImage` show.

import {
  RequestError,
  type Requester,
  connectSystemChannel,
} from "./system-channel.ts";

/** A picture that was fetched, as the WireOS server serves it. */
export interface NetImage {
  /** Its path on the WireOS server, for `new Image(path)` or a
   * style's `backgroundImage`. */
  readonly path: string;
  readonly width: number;
  readonly height: number;
}

/** A fetch failed: the user did not allow the host, the host could not
 * be reached or answered with an error, or what came was too large or
 * not what was asked for. `message` says which. */
export class NetError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "NetError";
  }
}

/** The longest URL that may be fetched. */
export const MAX_URL_LENGTH = 2048;

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** The internet, through the system. */
export class Net {
  constructor(private readonly channel: Requester) {}

  /** The internet over the app's system channel, which an app with the
   * permission `net` has. */
  static async connect(): Promise<Net> {
    return new Net(await connectSystemChannel());
  }

  private async fetch(url: string, as: "text" | "image"): Promise<unknown> {
    if (url.length > MAX_URL_LENGTH || !url.startsWith("https://")) {
      throw new NetError(
        `only https URLs of at most ${MAX_URL_LENGTH} characters can be fetched`,
      );
    }
    try {
      return await this.channel.request("net.fetch", { url, as });
    } catch (error) {
      throw new NetError(
        error instanceof RequestError || error instanceof Error
          ? error.message
          : String(error),
      );
    }
  }

  /** The text at `url`, such as a page or the body of an API's answer.
   * At most 48 KiB. */
  async text(url: string): Promise<string> {
    const result = await this.fetch(url, "text");
    if (!isObject(result) || typeof result["text"] !== "string") {
      throw new NetError("the system answered with no text");
    }
    return result["text"];
  }

  /** The JSON at `url`, parsed. */
  async json(url: string): Promise<unknown> {
    const text = await this.text(url);
    try {
      return JSON.parse(text) as unknown;
    } catch {
      throw new NetError(`${url} did not answer with JSON`);
    }
  }

  /** The picture at `url`, a PNG, JPEG, GIF, or WebP, of at most 8 MiB
   * and 4096 pixels on a side, as a path to show. */
  async image(url: string): Promise<NetImage> {
    const result = await this.fetch(url, "image");
    if (
      !isObject(result) ||
      typeof result["path"] !== "string" ||
      !result["path"].startsWith("/") ||
      typeof result["width"] !== "number" ||
      typeof result["height"] !== "number"
    ) {
      throw new NetError("the system answered with no picture");
    }
    return {
      path: result["path"],
      width: result["width"],
      height: result["height"],
    };
  }
}

// The system channel: how an app asks the system for something, as
// docs/system-channel.md describes it. This is the app's end.
//
// The channel carries JSON-RPC 2.0 over the socket that is the app's
// descriptor 3: the app sends requests, the service answers each with
// one response, and the service sends events. The service also sends
// requests of its own, MCP's to an app that is an MCP server, which the
// app answers. Each message is preceded by its length, as on the
// ViewWire stream.
//
// What the service sends is checked like any input. A message that is
// not a response to a waiting request, an event, or a request closes
// the channel, since nothing after it can be trusted.

import {
  type Connect,
  Frames,
  type Stream,
  connectDescriptor,
  frame,
} from "viewwire";

/** The longest message the channel carries, in bytes. */
export const MAX_MESSAGE_LENGTH = 64 * 1024;

/** The descriptor an app with a permission has its system channel on. */
export const SYSTEM_CHANNEL_DESCRIPTOR = 3;

/** How many bytes may wait for the service to take them before the
 * channel gives up. */
const MAX_QUEUED = 4 * MAX_MESSAGE_LENGTH;

/** The largest whole number an `id` may be: 2^53 - 1. */
const MAX_ID = Number.MAX_SAFE_INTEGER;

/** The service answered a request with an error. */
export class RequestError extends Error {
  constructor(
    /** The JSON-RPC error code, such as -32602 for invalid parameters. */
    readonly code: number,
    message: string,
  ) {
    super(message);
    this.name = "RequestError";
  }
}

/** The channel closed, or was closed, before a request was answered. */
export class ChannelClosed extends Error {
  constructor(why: string) {
    super(`the system channel is closed: ${why}`);
    this.name = "ChannelClosed";
  }
}

/** The parameters of a request or an event, by name. */
export type Params = Readonly<Record<string, unknown>>;

/** What is called for each event: its method, such as `apps.closing`,
 * and its parameters, which are whatever the service sent. */
export type EventHandler = (method: string, params: Params) => void;

/** What answers a request the service sends: the request, a JSON-RPC
 * message whose `id` is a whole number and whose `params`, if any, are
 * an object, and the response, a JSON-RPC message with the same `id`.
 * `McpServer.handle` is one. */
export type RequestHandler = (
  request: Readonly<Record<string, unknown>>,
) => Promise<object | undefined>;

/** The JSON-RPC error of a method the app does not answer. */
const METHOD_NOT_FOUND = -32601;
/** The JSON-RPC error of a response that the app cannot send. */
const INTERNAL_ERROR = -32603;

/** What sends requests and hears events: a `SystemChannel`, or what
 * stands in for one in a test. */
export interface Requester {
  /** Sends a request. The promise is fulfilled with the result, and
   * rejected with a `RequestError` if the service answers with an
   * error, or a `ChannelClosed` if it never answers. */
  request(method: string, params?: Params): Promise<unknown>;
  /** Has `handler` called for every event from now on. */
  onEvent(handler: EventHandler): void;
}

/** The most events kept for the first handler: more, before an app
 * listens, is a service gone wrong. */
const MAX_EARLY_EVENTS = 64;

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** A request that waits for its response. */
interface Waiting {
  resolve(result: unknown): void;
  reject(error: Error): void;
}

/** The app's end of the system channel. */
export class SystemChannel implements Requester {
  private readonly stream: Stream;
  private readonly frames = new Frames();
  private readonly waiting = new Map<number, Waiting>();
  private readonly handlers: EventHandler[] = [];
  private server: RequestHandler | undefined;
  private nextId = 1;
  private closedBecause: string | undefined;
  /** The events that came before any handler was set, which the first
   * one hears; `undefined` once there is one. */
  private early: [string, Params][] | undefined = [];

  /** Opens the channel on the stream that `connect` opens. Throws if
   * there is none. */
  constructor(connect: Connect) {
    this.stream = connect({
      data: (bytes) => this.receive(bytes),
      end: () => this.shut("the service closed it"),
      error: (error) => this.shut(String(error)),
    });
  }

  /** Whether the channel is closed: nothing more is sent or heard. */
  get closed(): boolean {
    return this.closedBecause !== undefined;
  }

  /** Closes the channel. Requests that wait are rejected. */
  close(): void {
    this.shut("the app closed it");
  }

  private shut(why: string): void {
    if (this.closedBecause !== undefined) {
      return;
    }
    this.closedBecause = why;
    this.stream.close();
    const waiting = [...this.waiting.values()];
    this.waiting.clear();
    for (const request of waiting) {
      request.reject(new ChannelClosed(why));
    }
  }

  request(method: string, params: Params = {}): Promise<unknown> {
    return new Promise((resolve, reject) => {
      if (this.closedBecause !== undefined) {
        reject(new ChannelClosed(this.closedBecause));
        return;
      }
      const id = this.nextId;
      const text = JSON.stringify({ jsonrpc: "2.0", id, method, params });
      const message = new TextEncoder().encode(text);
      if (message.length > MAX_MESSAGE_LENGTH) {
        reject(
          new RangeError(`a request of ${message.length} bytes is too long`),
        );
        return;
      }
      this.nextId += 1;
      this.waiting.set(id, { resolve, reject });
      this.stream.write(frame(message));
      if (this.stream.queued > MAX_QUEUED) {
        this.shut("the service does not read");
      }
    });
  }

  onEvent(handler: EventHandler): void {
    this.handlers.push(handler);
    // The events that came before the first handler, as one the service
    // sends as soon as the app starts, before the app is served.
    const early = this.early;
    this.early = undefined;
    for (const [method, params] of early ?? []) {
      this.deliver(method, params);
    }
  }

  /** Sends a notification: a message with a method and no `id`, which
   * nothing answers. An app's system channel carries none, and the
   * service stops an app that sends one; the agent's channel, which is
   * framed the same way, carries its progress so. Dropped once the
   * channel is closed; one too long to send throws. */
  notify(method: string, params: Params = {}): void {
    const text = JSON.stringify({ jsonrpc: "2.0", method, params });
    const message = new TextEncoder().encode(text);
    if (message.length > MAX_MESSAGE_LENGTH) {
      throw new RangeError(
        `a notification of ${message.length} bytes is too long`,
      );
    }
    this.send(JSON.parse(text) as object);
  }

  /** Has `handler` answer the requests the service sends from now on.
   * Without one, each is answered with an error. */
  serve(handler: RequestHandler): void {
    this.server = handler;
  }

  /** Sends a message the app made, which fits in one. */
  private send(message: object): void {
    if (this.closedBecause === undefined) {
      this.stream.write(
        frame(new TextEncoder().encode(JSON.stringify(message))),
      );
      if (this.stream.queued > MAX_QUEUED) {
        this.shut("the service does not read");
      }
    }
  }

  /** Answers a request from the service, with what the handler says, or
   * with an error if there is no handler, the handler fails, or its
   * response is too long to send. */
  private async answer(id: number, request: Record<string, unknown>) {
    const failed = (code: number, message: string) => ({
      jsonrpc: "2.0",
      id,
      error: { code, message },
    });
    let response: object | undefined;
    try {
      response = this.server
        ? await this.server(request)
        : failed(METHOD_NOT_FOUND, "no such method");
    } catch (error) {
      console.error("the handler of a request from the service failed:", error);
      response = failed(INTERNAL_ERROR, "internal error");
    }
    if (response === undefined) {
      return;
    }
    const length = new TextEncoder().encode(JSON.stringify(response)).length;
    this.send(
      length > MAX_MESSAGE_LENGTH
        ? failed(INTERNAL_ERROR, `a response of ${length} bytes is too long`)
        : response,
    );
  }

  private receive(bytes: Uint8Array): void {
    if (this.closed) {
      return;
    }
    this.frames.push(bytes);
    try {
      for (;;) {
        const message = this.frames.nextMessage();
        if (!message) {
          // A longer message is not waited for.
          if (this.frames.pendingLength > MAX_MESSAGE_LENGTH + 4) {
            throw new Error("a message is too long");
          }
          return;
        }
        this.handle(message);
        if (this.closed) {
          return;
        }
      }
    } catch (error) {
      this.shut(error instanceof Error ? error.message : String(error));
    }
  }

  /** Handles one message from the service. Throws if it is neither a
   * response to a request that waits nor an event. */
  private handle(bytes: Uint8Array): void {
    if (bytes.length > MAX_MESSAGE_LENGTH) {
      throw new Error("a message is too long");
    }
    // Both throw for what is not UTF-8 or not JSON.
    const text = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
    const message: unknown = JSON.parse(text);
    if (!isObject(message) || message["jsonrpc"] !== "2.0") {
      throw new Error("a message is not JSON-RPC 2.0");
    }
    // Only what the message itself has counts, not what every object
    // has.
    const has = (name: string) => Object.hasOwn(message, name);
    if (!has("id")) {
      this.event(message);
      return;
    }
    const { id, result, error } = message;
    const wholeId =
      typeof id === "number" && Number.isInteger(id) && Math.abs(id) <= MAX_ID;
    if (has("method")) {
      const { method, params } = message;
      if (!wholeId || typeof method !== "string") {
        throw new Error("a request from the service is not one");
      }
      if (has("params") && !isObject(params)) {
        throw new Error("a request's params are not an object");
      }
      void this.answer(id as number, message);
      return;
    }
    const waiting = wholeId ? this.waiting.get(id as number) : undefined;
    if (!waiting) {
      throw new Error("a message answers no request");
    }
    if (has("result") === has("error")) {
      throw new Error("a response has not one of a result and an error");
    }
    if (has("error")) {
      if (
        !isObject(error) ||
        typeof error["code"] !== "number" ||
        !Number.isInteger(error["code"]) ||
        typeof error["message"] !== "string"
      ) {
        throw new Error("a response's error is not one");
      }
      this.waiting.delete(id as number);
      waiting.reject(new RequestError(error["code"], error["message"]));
    } else {
      this.waiting.delete(id as number);
      waiting.resolve(result);
    }
  }

  /** Passes an event to the handlers. Throws if the message is none. */
  private event(message: Record<string, unknown>): void {
    const { method, params = {} } = message;
    if (typeof method !== "string" || !isObject(params)) {
      throw new Error("a message is neither a response nor an event");
    }
    if (this.early !== undefined) {
      if (this.early.length < MAX_EARLY_EVENTS) {
        this.early.push([method, params]);
      }
      return;
    }
    this.deliver(method, params);
  }

  /** Passes an event to the handlers there are. */
  private deliver(method: string, params: Params): void {
    for (const handler of [...this.handlers]) {
      // What a handler throws is the app's own mistake, not a message
      // gone wrong: the channel stays, and the other handlers hear.
      try {
        handler(method, params);
      } catch (error) {
        console.error(`the handler of the event ${method} failed:`, error);
      }
    }
  }
}

/** Opens the system channel of this process, on its descriptor 3. The
 * promise is rejected if the app has none, as an app without a
 * permission, or one started from a shell. */
export async function connectSystemChannel(): Promise<SystemChannel> {
  return new SystemChannel(await connectDescriptor(SYSTEM_CHANNEL_DESCRIPTOR));
}

// The system channel: how an app asks the system for something, as
// docs/system-channel.md describes it. This is the app's end.
//
// The channel carries JSON-RPC 2.0 over the socket that is the app's
// descriptor 3: the app sends requests, the service answers each with
// one response, and the service sends events. Each message is preceded
// by its length, as on the ViewWire stream.
//
// What the service sends is checked like any input. A message that is
// not a response to a waiting request or an event closes the channel,
// since nothing after it can be trusted.

/** The longest message the channel carries, in bytes. */
export const MAX_MESSAGE_LENGTH = 64 * 1024;

/** The descriptor an app with a permission has its system channel on. */
export const SYSTEM_CHANNEL_DESCRIPTOR = 3;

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

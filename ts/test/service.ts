// The service's end of a system channel that is not a socket, for tests.

import { type Connect, Frames, type StreamHandlers, frame } from "viewwire";

export class Service {
  private handlers: StreamHandlers | undefined;
  private readonly frames = new Frames();
  /** Whether the app closed its end. */
  closed = false;
  /** How many bytes the stream says wait for the service. */
  queued = 0;

  readonly connect: Connect = (handlers) => {
    this.handlers = handlers;
    const queued = () => this.queued;
    return {
      write: (bytes) => this.frames.push(bytes),
      get queued() {
        return queued();
      },
      close: () => {
        this.closed = true;
      },
    };
  };

  /** The messages the app sent since the last call. */
  received(): unknown[] {
    const messages: unknown[] = [];
    for (
      let message = this.frames.nextMessage();
      message;
      message = this.frames.nextMessage()
    ) {
      messages.push(JSON.parse(new TextDecoder().decode(message)));
    }
    return messages;
  }

  /** Sends bytes as they are. */
  sendBytes(bytes: Uint8Array): void {
    this.handlers?.data(bytes);
  }

  /** Sends text as one message. */
  sendText(text: string): void {
    this.sendBytes(frame(new TextEncoder().encode(text)));
  }

  /** Sends a JSON-RPC message with these members. */
  send(members: Record<string, unknown>): void {
    this.sendText(JSON.stringify({ jsonrpc: "2.0", ...members }));
  }

  /** Closes the stream, as a service that is gone. */
  end(): void {
    this.handlers?.end();
  }

  /** Fails the stream. */
  fail(error: unknown): void {
    this.handlers?.error(error);
  }
}

// Server-sent events, as OpenRouter streams a chat completion: lines of
// `data: JSON`, an empty line after each event, comments that start
// with a colon (OpenRouter sends `: OPENROUTER PROCESSING` while it
// waits), and `data: [DONE]` at the end.

/** The longest line that is kept while it is incomplete: a chunk of a
 * completion is a few hundred bytes. */
export const MAX_LINE_LENGTH = 1024 * 1024;

/** Yields the data of each event of `body`, parsed as JSON, until
 * `[DONE]` or the end of the body. Throws for data that is not JSON, or
 * a line longer than `MAX_LINE_LENGTH`. */
export async function* events(
  body: AsyncIterable<Uint8Array>,
): AsyncGenerator<unknown> {
  const decoder = new TextDecoder();
  let pending = "";
  let data: string[] = [];
  for await (const chunk of body) {
    pending += decoder.decode(chunk, { stream: true });
    let end = pending.indexOf("\n");
    while (end >= 0) {
      const line = pending.slice(0, end).replace(/\r$/, "");
      pending = pending.slice(end + 1);
      if (line === "") {
        if (data.length > 0) {
          const text = data.join("\n");
          data = [];
          if (text === "[DONE]") {
            return;
          }
          yield JSON.parse(text);
        }
      } else if (line.startsWith("data:")) {
        data.push(line.slice(5).replace(/^ /, ""));
      }
      // Comments, and fields other than data, are not used.
      end = pending.indexOf("\n");
    }
    if (pending.length > MAX_LINE_LENGTH) {
      throw new Error("a line of the stream is too long");
    }
  }
  const text = data.join("\n");
  if (data.length > 0 && text !== "[DONE]") {
    yield JSON.parse(text);
  }
}

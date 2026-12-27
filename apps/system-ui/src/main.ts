// Runs the system UI for the launcher service, which is at the other end
// of standard input, for what is drawn, and of descriptor 3, the system
// channel.

import { serveOnStdin } from "viewwire";
import { SystemUi as Area, connectSystemChannel } from "wireos";
import { SystemUi } from "./system-ui.ts";

try {
  const channel = await connectSystemChannel();
  await serveOnStdin(new SystemUi(new Area(channel)));
} catch (error) {
  console.error(
    `system-ui: ${error instanceof Error ? error.message : String(error)}`,
  );
  process.exit(1);
}

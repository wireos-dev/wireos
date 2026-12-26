// Runs the launcher app for the launcher service, which is at the other
// end of standard input, for what is drawn, and of descriptor 3, the
// system channel.

import { serveOnStdin } from "viewwire";
import { Apps, connectSystemChannel } from "wireos";
import { Launcher } from "./launcher.ts";

try {
  const channel = await connectSystemChannel();
  await serveOnStdin(new Launcher(new Apps(channel)));
} catch (error) {
  console.error(
    `launcher: ${error instanceof Error ? error.message : String(error)}`,
  );
  process.exit(1);
}

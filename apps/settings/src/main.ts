// Runs the Settings app for the launcher service, which is at the other
// end of standard input, for what is drawn, and of descriptor 3, the
// system channel, where it reads and sets every app's settings.

import { serveOnStdin } from "viewwire";
import { SettingsEditor, connectSystemChannel } from "wireos";
import { SettingsAppView } from "./settings.tsx";

try {
  const channel = await connectSystemChannel();
  await serveOnStdin(new SettingsAppView(new SettingsEditor(channel)));
} catch (error) {
  console.error(
    `settings: ${error instanceof Error ? error.message : String(error)}`,
  );
  process.exit(1);
}

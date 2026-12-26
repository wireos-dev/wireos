// Runs the orchestrator for the launcher service, which is at the other
// end of standard input. The orchestrator asks nothing of the system, so
// it has no system channel.

import { serveOnStdin } from "viewwire";
import { Orchestrator } from "./orchestrator.ts";

try {
  await serveOnStdin(new Orchestrator());
} catch (error) {
  console.error(
    `orchestrator: ${error instanceof Error ? error.message : String(error)}`,
  );
  process.exit(1);
}

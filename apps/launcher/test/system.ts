// What stands in for the system in tests of the launcher app.

import {
  type AppInfo,
  type AppsArea,
  type AppsEvent,
  type Icon,
  RequestError,
} from "wireos";
import { APPS } from "./apps.ts";

/** What stands in for the area `apps` of the system channel. */
export class FakeApps implements AppsArea {
  /** What was asked for, in order. */
  readonly opened: [id: string, icon: Icon][] = [];
  readonly moved: [id: string, icon: Icon][] = [];
  /** Whether the next `apps.open` is refused. */
  refuse = false;
  private readonly handlers: ((event: AppsEvent) => void)[] = [];
  private listed: ((apps: AppInfo[]) => void) | undefined;

  /** Answers `apps.list`, which waits until then. */
  list(): Promise<AppInfo[]> {
    return new Promise((resolve) => {
      this.listed = resolve;
    });
  }

  /** Gives the launcher app its list. */
  async answerList(apps: readonly AppInfo[] = APPS): Promise<void> {
    this.listed?.([...apps]);
    await settled();
  }

  open(id: string, icon: Icon): Promise<void> {
    this.opened.push([id, icon]);
    if (this.refuse) {
      this.refuse = false;
      const refusal = new RequestError(-32000, "an app is open already");
      return Promise.reject(refusal);
    }
    return Promise.resolve();
  }

  setIcon(id: string, icon: Icon): Promise<void> {
    this.moved.push([id, icon]);
    return Promise.resolve();
  }

  onEvent(handler: (event: AppsEvent) => void): void {
    this.handlers.push(handler);
  }

  /** Sends an event, as the service does. */
  emit(kind: AppsEvent["kind"], id: string): void {
    for (const handler of this.handlers) {
      handler({ kind, id });
    }
  }
}

/** Lets what waits for a promise run. */
export function settled(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

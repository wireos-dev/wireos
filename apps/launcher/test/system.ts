// What stands in for the system in tests of the launcher app.

import {
  type AppInfo,
  type AppList,
  type AppsArea,
  type AppsEvent,
  type Icon,
  type OpenApp,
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
  /** Whether `apps.open` waits for `answerOpen`, as while the request
   * and the service's events cross. */
  hold = false;
  private held: ((refused: boolean) => void) | undefined;
  private readonly handlers: ((event: AppsEvent) => void)[] = [];
  private listed: ((list: AppList) => void) | undefined;
  private unlisted: ((error: Error) => void) | undefined;

  /** Answers `apps.list`, which waits until then. */
  list(): Promise<AppList> {
    return new Promise((resolve, reject) => {
      this.listed = resolve;
      this.unlisted = reject;
    });
  }

  /** Refuses `apps.list`. */
  async refuseList(): Promise<void> {
    this.unlisted?.(new RequestError(-32001, "no permission"));
    await settled();
  }

  /** Gives the launcher app its list, with the app that is `open`. */
  async answerList(
    apps: readonly AppInfo[] = APPS,
    open?: OpenApp,
  ): Promise<void> {
    this.listed?.(open ? { apps: [...apps], open } : { apps: [...apps] });
    await settled();
  }

  open(id: string, icon: Icon): Promise<void> {
    this.opened.push([id, icon]);
    const refusal = new RequestError(-32000, "another app is open");
    if (this.hold) {
      return new Promise((resolve, reject) => {
        this.held = (refused) => (refused ? reject(refusal) : resolve());
      });
    }
    if (this.refuse) {
      this.refuse = false;
      return Promise.reject(refusal);
    }
    return Promise.resolve();
  }

  /** Answers the `apps.open` that waits. */
  async answerOpen(refused: boolean): Promise<void> {
    this.held?.(refused);
    await settled();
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

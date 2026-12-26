// What an app uses to talk to WireOS.

export {
  type AppInfo,
  type AppList,
  Apps,
  type AppsArea,
  type AppsEvent,
  type Icon,
  InvalidResult,
  type OpenApp,
} from "./apps.ts";
export {
  ChannelClosed,
  type EventHandler,
  MAX_MESSAGE_LENGTH,
  type Params,
  RequestError,
  type Requester,
  SYSTEM_CHANNEL_DESCRIPTOR,
  SystemChannel,
  connectSystemChannel,
} from "./system-channel.ts";

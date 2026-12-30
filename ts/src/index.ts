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
  type RequestHandler,
  RequestError,
  type Requester,
  SYSTEM_CHANNEL_DESCRIPTOR,
  SystemChannel,
  connectSystemChannel,
} from "./system-channel.ts";
export { MAX_URL_LENGTH, Net, NetError, type NetImage } from "./net.ts";
export {
  MAX_ID_LENGTH,
  MAX_SHORTCUTS,
  MAX_LABEL_CHARS,
  MAX_MENU_GROUPS,
  MAX_MENU_ITEMS,
  Menu,
  type MenuArea,
  type MenuEntry,
  type MenuGroup,
  type MenuItem,
  isGroup,
} from "./menu.ts";
export {
  type MenuOwner,
  type PromptExchange,
  type PromptState,
  type PromptUsage,
  type PromptWorking,
  type PromptView,
  SystemUi,
  type SystemUiArea,
  type ShortcutModifier,
  type SystemUiEvent,
  systemUiEvent,
} from "./system-ui.ts";
export {
  type ApiKeyState,
  type AppSettings,
  type Choices,
  PREVIEW_ASPECT,
  type Preview,
  type PreviewElement,
  type SettingInfo,
  type SettingValue,
  type SettingValues,
  Settings,
  type SettingsApp,
  SettingsEditor,
  type SettingsEditorArea,
  type SettingsEditorHandler,
  type SettingsHandler,
} from "./settings.ts";

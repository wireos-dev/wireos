// What makes an app an MCP server, for the AI agents that reach apps
// through the system: `import { McpServer } from "wireos/mcp"`.

export {
  type ArraySchema,
  type BooleanSchema,
  DEFAULT_MAX_ITEMS,
  DEFAULT_MAX_LENGTH,
  type NumberSchema,
  type ObjectSchema,
  type Schema,
  type StringFormat,
  type StringSchema,
  invalid,
} from "./schema.ts";
export {
  ASKS_USER_KEY,
  ErrorCode,
  MAX_INSTRUCTIONS,
  McpServer,
  PROTOCOL_VERSION,
  type Response,
  type ServerInfo,
  TOOLS_TTL_MS,
  type Tool,
  type ToolAnnotations,
  ToolError,
  type ToolHandler,
} from "./server.ts";

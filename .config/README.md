# .config/

Private settings for this checkout. Git tracks only the skeleton (this
file, `.gitignore`, and the `*.example` templates); every other file
here is ignored, so nothing added here is committed or pushed, and
`scripts/check-tracked.sh` refuses one that is.

| File | What it holds |
| --- | --- |
| `openrouter.toml` | The OpenRouter API key, `api_key`. Must be mode 600 |

## openrouter.toml

Copy the template, make it readable by you alone, then put your key in
it:

```sh
cp .config/openrouter.toml.example .config/openrouter.toml
chmod 600 .config/openrouter.toml
# then edit api_key in .config/openrouter.toml
```

```toml
api_key = "sk-or-v1-..."
```

A file that others can read, a mode other than 600, is refused: the
system then runs without a key, its prompt fields grayed out and saying
that the key is missing, and says why in its log.

Which model is asked is not in this file: it is chosen in the Settings
app, Model under System
([design decision 36](../docs/design-decisions.md#36-the-model-is-a-setting-of-the-system-and-the-file-keeps-only-the-key)).
A `model` or `generator_model` line left in an older file is ignored,
and the log says so; delete it.

For experiments, `WIREOS_OPENROUTER_MODEL` in the server's environment
names another of OpenRouter's model IDs in place of the setting, for
the prompt field under an app and for writing apps from the home screen
([AI-generated apps](../docs/generative-apps.md)) alike. For example:

```sh
WIREOS_OPENROUTER_MODEL=anthropic/claude-sonnet-5.6 scripts/start-world.sh --listen 127.0.0.1:8081
WIREOS_OPENROUTER_MODEL=deepseek/deepseek-v4.1-flash-1214 \
    uv run --with playwright scripts/test-generated-apps.py --no-build
```

Some of the IDs that were tried:

| Model | ID |
| --- | --- |
| GPT-6 Luna | `openai/gpt-6-luna` |
| Claude Opus 5.6 | `anthropic/claude-opus-5.6` |
| Claude Sonnet 5.6 | `anthropic/claude-sonnet-5.6` |
| DeepSeek V4.1 Flash, of 2026-12-14 | `deepseek/deepseek-v4.1-flash-1214` |

An ID with a date, as DeepSeek's here, names one release, which does
not change under you; `deepseek/deepseek-v4.1-flash` follows the
newest. <https://openrouter.ai/models> lists them all.

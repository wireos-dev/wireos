# .config/

Private settings for this checkout. Git tracks only the skeleton (this
file, `.gitignore`, and the `*.example` templates); every other file
here is ignored, so nothing added here is committed or pushed, and
`scripts/check-tracked.sh` refuses one that is.

| File | What it holds |
| --- | --- |
| `openrouter.toml` | The OpenRouter API key, `api_key`, the model to ask, `model`, and the model that writes apps, `generator_model`, if another. Must be mode 600 |

## openrouter.toml

Copy the template, make it readable by you alone, then put your key in
it:

```sh
cp .config/openrouter.toml.example .config/openrouter.toml
chmod 600 .config/openrouter.toml
# then edit api_key and model in .config/openrouter.toml
```

```toml
api_key = "sk-or-v1-..."
model = "anthropic/claude-sonnet-5.6"
```

A file that others can read, a mode other than 600, is refused: the
system then runs without a model, and says why in its log.

`model` is one of OpenRouter's model IDs, such as:

| Model | ID |
| --- | --- |
| Claude Opus 5.6 | `anthropic/claude-opus-5.6` |
| Claude Sonnet 5.6 | `anthropic/claude-sonnet-5.6` |
| DeepSeek V4.1 Flash, of 2026-12-14 | `deepseek/deepseek-v4.1-flash-1214` |

An ID with a date, as DeepSeek's here, names one release, which does
not change under you; `deepseek/deepseek-v4.1-flash` follows the
newest. <https://openrouter.ai/models> lists them all.

`generator_model`, optional, is the model that writes an app from what
the user types on the home screen
([Generated apps](../docs/generative-apps.md)); without it, `model` does.
`WIREOS_GENERATOR_MODEL` in the server's environment names another for
a run, without editing the file. DeepSeek V4.1 Flash writes the apps of
the examples for about a cent each; Claude Sonnet for about 15 cents.

```toml
generator_model = "deepseek/deepseek-v4.1-flash-1214"
```


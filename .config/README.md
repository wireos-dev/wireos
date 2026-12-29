# .config/

Private settings for this checkout. Git tracks only the skeleton (this
file, `.gitignore`, and the `*.example` templates); every other file
here is ignored, so nothing added here is committed or pushed, and
`scripts/check-tracked.sh` refuses one that is.

| File | What it holds |
| --- | --- |
| `openrouter_api_key` | Your OpenRouter API key, on one line, from <https://openrouter.ai/keys>. Must be mode 600 |
| `openrouter_model` | The model to ask, on one line, as OpenRouter names it |

## The key

Copy the template, make it readable by you alone, then put your key on
its one line:

```sh
cp .config/openrouter_api_key.example .config/openrouter_api_key
chmod 600 .config/openrouter_api_key
# then edit .config/openrouter_api_key
```

Or, with the key on the clipboard, so that it never lands in the
shell's history:

```sh
(umask 077 && xclip -selection clipboard -o > .config/openrouter_api_key)   # Linux, X11
(umask 077 && wl-paste > .config/openrouter_api_key)                        # Linux, Wayland
(umask 077 && pbpaste > .config/openrouter_api_key)                         # macOS
```

A key file that others can read, a mode other than 600, is refused:
the system then runs without a model, and says why in its log.

## The model

```sh
cp .config/openrouter_model.example .config/openrouter_model
```

and put one of OpenRouter's model IDs on its line, such as:

| Model | ID |
| --- | --- |
| Claude Opus 5.6 | `anthropic/claude-opus-5.6` |
| Claude Sonnet 5.6 | `anthropic/claude-sonnet-5.6` |
| DeepSeek V4.1 Flash, of 2026-12-14 | `deepseek/deepseek-v4.1-flash-1214` |

An ID with a date, as DeepSeek's here, names one release, which does
not change under you; `deepseek/deepseek-v4.1-flash` follows the
newest. <https://openrouter.ai/models> lists them all.

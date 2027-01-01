#!/usr/bin/env python3
"""Tests the rich text editor end to end, in Chromium and WebKit.

Each scenario edits a note of the Notes app the way a person does, with
the pointer, a finger, or the keyboard, on the system that
scripts/make-world.sh built, served by a server of its own on a free
port. It then checks the Markdown that the web display reported to the
app, and, once the note is closed and opened again, the Markdown that
the app kept and the display built the note from again. Checks of the
page's content itself, such as that pasted markup never becomes
elements, are made where a scenario says so.

The scenarios run in variants, each in a page of its own that is used
again from one scenario to the next:

- mouse: every scenario, with the pointer and the keyboard.
- touch: the scenarios that tap, with a touch screen, as on an iPad.
- mac: the keyboard shortcuts, with Command, as on a Mac.
- slow: the scenarios that race, with a random delay on each message of
  the WebSocket in each direction, which keeps their order, from a fixed
  seed, so that a failure happens again with the same seed; in Chromium
  with its CPU slowed down too.

The matrix, every block of the toolbar changed into every other on one
line and on one of two, with a style across, runs only with --matrix:
it adds 648 runs in the two browsers to the others, two hours or more.

The system is built with scripts/make-world.sh --without-ports; with
--local, from the checkouts under world/ as they are. --url tests a
server that runs already instead, and builds nothing.

Requires Python 3.10 or later, Playwright, and its Chromium and WebKit,
which uv fetches and installs once:

    uv run --with playwright playwright install chromium webkit
    uv run --with playwright playwright install-deps webkit   # as root, once
    uv run --with playwright scripts/test-rich-text.py

The exit status is 1 if a scenario fails. Chromium draws in software
here, and each frame takes a while: it is the slower of the two.
"""

import argparse
import contextlib
import dataclasses
import json
import os
import socket
import subprocess
import sys
import time
import urllib.request
from dataclasses import dataclass, field
from pathlib import Path

from playwright.sync_api import Error as PlaywrightError
from playwright.sync_api import sync_playwright
import browser as browser_flags

ROOT = Path(__file__).resolve().parent.parent

# The page in CSS pixels, at one device pixel each. The display draws two
# device pixels per logical pixel, so the screen is 700 logical pixels
# wide: Notes shows one pane at a time and the whole toolbar, and below
# 720 it stays that way.
VIEWPORT = {"width": 1400, "height": 600}

# Where Notes and its controls are, in CSS pixels of that viewport: the
# launcher app's icon, the list's New Note, the editor's back button, the
# first note of the list (the one changed last), and the toolbar's
# buttons, in the order app.tsx lays them out.
NOTES_ICON = (700, 211)
NEW_NOTE = (1270, 155)
BACK = (118, 150)
FIRST_NOTE = (300, 330)
SECOND_NOTE = (300, 438)
# Part of the toolbar's first row with no button, right of Redo.
TOOLBAR_GAP = (1250, 150)
# A place in the editor below its text, which puts the caret at the end:
# above the prompt field under Notes, which stays there, grayed out,
# when the server has no OpenRouter API key, and starts at 472.
EDITOR_END = (1300, 440)
TOOLS = {
    "title": (300, 150),
    "heading": (478, 150),
    "subheading": (639, 150),
    "body": (774, 150),
    "monospaced": (918, 150),
    "undo": (1035, 150),
    "redo": (1125, 150),
    "bold": (65, 226),
    "italic": (155, 226),
    "underline": (245, 226),
    "strikethrough": (335, 226),
    "bulleted": (425, 226),
    "dashed": (515, 226),
    "numbered": (614, 226),
    "checklist": (716, 226),
    "outdent": (819, 226),
    "indent": (917, 226),
}

# How long the page must have sent and received nothing for it to count
# as settled, in milliseconds, besides having drawn a frame since.
QUIET_MS = 200
SETTLE_TIMEOUT_MS = 60_000

# The most a message waits in the slow variant, in each direction, in
# milliseconds, and how much Chromium's CPU is slowed down there.
SLOW_UP_MS = 120
SLOW_DOWN_MS = 120
SLOW_CPU = 2

# Runs in the page before its scripts. It counts frames, notes when the
# WebSocket last carried a message, delays messages in the slow variant,
# keeps the value of the last text field event the display sent, decoded from its Protocol Buffers, and can make the page look
# like a Mac's.
INIT = """
(() => {
  const params = window.__richText || {};
  if (params.mac) {
    Object.defineProperty(navigator, 'platform', { get: () => 'MacIntel' });
    Object.defineProperty(navigator, 'userAgentData', { get: () => undefined });
  }
  window.__xss = false;
  window.alert = () => { window.__xss = true; };
  let seed = (params.seed || 1) >>> 0;
  const random = () => {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return seed / 4294967296;
  };
  const state = window.__traffic = {
    pending: 0, last: performance.now(), frames: 0, open: false, value: null, shown: null, log: [], rebuilds: 0,
  };
  // Keys and presses the page has seen: Playwright's WebKit can return
  // from a key press before the page has it.
  state.keyups = 0;
  state.pointerups = 0;
  addEventListener('keyup', () => { state.keyups += 1; }, true);
  addEventListener('pointerup', () => { state.pointerups += 1; }, true);
  // What happened last, to say in a failure.
  const note = (what) => {
    state.log.push([Math.round(performance.now()), ...what]);
    state.log.splice(0, state.log.length - 30);
  };
  for (const name of ['keydown', 'keyup', 'input', 'pointerdown', 'pointerup', 'focusin', 'focusout']) {
    addEventListener(name, (event) => note([name, event.key || event.inputType || '']), true);
  }
  const frame = () => { state.frames += 1; requestAnimationFrame(frame); };
  requestAnimationFrame(frame);

  // DisplayToApp.text_field (8): layer_id (1), kind (2), value (3).
  const varint = (bytes, at) => {
    let value = 0, shift = 0, byte;
    do { byte = bytes[at++]; value += (byte & 0x7f) * 2 ** shift; shift += 7; } while (byte & 0x80);
    return [value, at];
  };
  const fields = (bytes) => {
    const out = {};
    let at = 0;
    while (at < bytes.length) {
      let tag; [tag, at] = varint(bytes, at);
      const number = Math.floor(tag / 8), type = tag & 7;
      if (type === 0) { let v; [v, at] = varint(bytes, at); out[number] = v; }
      else if (type === 2) { let n; [n, at] = varint(bytes, at); out[number] = bytes.subarray(at, at + n); at += n; }
      else if (type === 1) at += 8;
      else if (type === 5) at += 4;
      else break;
    }
    return out;
  };
  const sent = (data) => {
    const bytes = ArrayBuffer.isView(data)
      ? new Uint8Array(data.buffer, data.byteOffset, data.byteLength)
      : new Uint8Array(data);
    const top = fields(bytes);
    if (!(top[8] instanceof Uint8Array)) return;
    const event = fields(top[8]);
    const value = event[3] ? new TextDecoder().decode(event[3]) : '';
    // Only a change (1) gives the app the text; a focus (2) or a blur
    // (3) carries it too.
    if (event[2] === 1) state.value = value;
    state.shown = value;
    note(['sent', event[2] || 0, value]);
  };

  // The display builds the editor's content from the app's text by
  // emptying it first: the app's text then replaced what the user did.
  const content = Object.getOwnPropertyDescriptor(Node.prototype, 'textContent');
  Object.defineProperty(Node.prototype, 'textContent', {
    get: content.get,
    set(value) {
      if (this.classList?.contains('viewwire-rich')) {
        state.rebuilds += 1;
        note(['rebuilt']);
      }
      content.set.call(this, value);
    },
  });

  const Real = window.WebSocket;
  // Each message waits in a queue of its direction: timers due within a
  // millisecond of each other can fire out of order, since their delays
  // are rounded, and each timer delivers the oldest message, as a
  // WebSocket keeps their order.
  const later = (socket, key, max, run) => {
    state.pending += 1;
    const due = Math.max(socket[key], performance.now()) + random() * max;
    socket[key] = due;
    const queue = socket.queues[key];
    queue.push(run);
    setTimeout(() => { state.pending -= 1; state.last = performance.now(); queue.shift()(); },
      due - performance.now());
  };
  class Watched extends Real {
    constructor(url, protocols) {
      super(url, protocols);
      this.upDue = 0;
      this.downDue = 0;
      this.queues = { upDue: [], downDue: [] };
      this.handler = null;
      super.onmessage = (event) => {
        state.last = performance.now();
        if (params.down) later(this, 'downDue', params.down, () => this.handler?.(event));
        else this.handler?.(event);
      };
      this.addEventListener('open', () => { state.open = true; });
    }
    set onmessage(handler) { this.handler = handler; }
    get onmessage() { return this.handler; }
    send(data) {
      state.last = performance.now();
      try { sent(data); } catch (error) { console.warn('test: cannot decode', error); }
      if (!params.up) return Real.prototype.send.call(this, data);
      const copy = ArrayBuffer.isView(data) ? data.slice() : data.slice(0);
      later(this, 'upDue', params.up, () => {
        if (this.readyState === Real.OPEN) Real.prototype.send.call(this, copy);
      });
    }
  }
  window.WebSocket = Watched;
})();
"""

# Whether the page has settled: nothing waits to be delivered, nothing
# was sent or received for a while, and a frame was drawn since, so that
# the display has reported what its controls did.
SETTLED = """([quiet, id]) => {
  const s = window.__traffic;
  if (!s || !s.open || s.pending > 0 || performance.now() - s.last < quiet) {
    if (s) s.mark = undefined;
    return false;
  }
  // A frame runs this page's callbacks and then the display's, which may
  // send what its controls did: settled once one ran with no message
  // since this wait, `id`, began.
  if (s.mark === undefined || s.markId !== id || s.markLast !== s.last) {
    s.mark = s.frames;
    s.markId = id;
    s.markLast = s.last;
    return false;
  }
  return s.frames > s.mark;
}"""

# Helpers in the page, on the editor, the rich text field's control.
HELPERS = """
window.__rt = {
  editor: () => document.querySelector('.viewwire-rich'),
  shown: () => {
    const editor = __rt.editor();
    return !!editor && editor.parentElement.style.display !== 'none';
  },
  // The text nodes of the editor, in order.
  texts: () => {
    const walker = document.createTreeWalker(__rt.editor(), NodeFilter.SHOW_TEXT);
    const out = [];
    while (walker.nextNode()) out.push(walker.currentNode);
    return out;
  },
  // The text node holding `text` and where `text` starts in it.
  find: (text) => {
    for (const node of __rt.texts()) {
      const at = node.data.indexOf(text);
      if (at >= 0) return [node, at];
    }
    throw new Error('no text ' + JSON.stringify(text) + ' in ' + __rt.editor().innerHTML);
  },
  focus: () => { if (document.activeElement !== __rt.editor()) __rt.editor().focus(); },
  select: ([from, to]) => {
    __rt.focus();
    const [a, at] = __rt.find(from);
    const [b, bt] = __rt.find(to);
    getSelection().setBaseAndExtent(a, at, b, bt + to.length);
  },
  caret: ([text, after]) => {
    __rt.focus();
    const [node, at] = __rt.find(text);
    const offset = after ? at + text.length : at;
    getSelection().setBaseAndExtent(node, offset, node, offset);
  },
  // The middle of `text` on the screen, or of the ring of the checklist
  // item that holds it, as display.css draws it: the item's ::before,
  // in the item's CSS pixels, which the field's transform scales.
  point: ([text, box]) => {
    const [node, at] = __rt.find(text);
    if (box) {
      const item = node.parentElement.closest('li');
      const rect = item.getBoundingClientRect();
      const ring = getComputedStyle(item, '::before');
      const scale = rect.width / item.offsetWidth;
      const middle = (start, size) => (parseFloat(ring[start]) + parseFloat(ring[size]) / 2) * scale;
      return [rect.left + middle('left', 'width'), rect.top + middle('top', 'height')];
    }
    const range = document.createRange();
    range.setStart(node, at);
    range.setEnd(node, at + text.length);
    const rect = range.getBoundingClientRect();
    return [rect.left + rect.width / 2, rect.top + rect.height / 2];
  },
  paste: ([text, html]) => {
    const data = new DataTransfer();
    if (text !== null) data.setData('text/plain', text);
    if (html !== null) data.setData('text/html', html);
    const event = new ClipboardEvent('paste', { clipboardData: data, bubbles: true, cancelable: true });
    document.activeElement.dispatchEvent(event);
  },
  // What of the editor's content no Markdown makes: elements and
  // attributes the display does not build, nor the browser's commands.
  unsafe: () => {
    const allowed = new Set(['H1', 'H2', 'H3', 'PRE', 'DIV', 'P', 'BR', 'UL', 'OL', 'LI',
      'B', 'STRONG', 'I', 'EM', 'U', 'S', 'STRIKE', 'SPAN', 'FONT']);
    const attributes = new Set(['data-marker', 'data-checked', 'style']);
    const out = [];
    for (const element of __rt.editor().querySelectorAll('*')) {
      if (!allowed.has(element.tagName)) out.push(element.tagName);
      for (const attribute of element.attributes) {
        if (!attributes.has(attribute.name)) out.push(element.tagName + '[' + attribute.name + ']');
      }
    }
    return out;
  },
  // What `root` draws of its text, as runs of the same look: the text,
  // and its font, the decorations of it and its ancestors, its color,
  // and the list and checklist state of its item.
  drawn: (root) => {
    root = root instanceof Node ? root : __rt.editor();
    const runs = [];
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    while (walker.nextNode()) {
      const node = walker.currentNode;
      if (!node.data) continue;
      const element = node.parentElement;
      const style = getComputedStyle(element);
      const decorations = new Set();
      for (let at = element; at && at !== root; at = at.parentElement) {
        for (const line of getComputedStyle(at).textDecorationLine.split(' ')) {
          if (line !== 'none') decorations.add(line);
        }
      }
      const item = element.closest('li');
      const list = item && root.contains(item) ? item.parentElement : null;
      const look = [
        'weight ' + style.fontWeight, style.fontStyle, style.fontSize, style.fontFamily,
        [...decorations].sort().join(' ') || 'undecorated', style.color,
        list ? `${list.tagName} ${list.dataset.marker || ''} ${item.dataset.checked === 'true' ? 'checked' : ''}` : 'no list',
      ].join(', ');
      const last = runs[runs.length - 1];
      if (last && last[1] === look) last[0] += node.data;
      else runs.push([node.data, look]);
    }
    return runs;
  },
  // What the editor would draw of `lines`, as rich.rs's `build` makes
  // them from Markdown: each line [kind, [[text, [style, ...]], ...]],
  // in a copy of the editor that nobody sees. The kinds and styles are
  // the toolbar's names; lists here are never nested.
  reference: ([lines]) => {
    const editor = __rt.editor();
    const copy = editor.cloneNode(false);
    copy.removeAttribute('contenteditable');
    copy.style.visibility = 'hidden';
    editor.parentElement.appendChild(copy);
    const tags = { title: 'H1', heading: 'H2', subheading: 'H3', monospaced: 'PRE', body: 'DIV' };
    const markers = { bulleted: 'bulleted', dashed: 'dashed', checklist: 'check' };
    const styles = { bold: 'B', italic: 'I', strikethrough: 'S', underline: 'U' };
    let list = null, listKind = null;
    for (const [kind, spans] of lines) {
      let line;
      if (kind in tags) {
        list = null;
        line = document.createElement(tags[kind]);
        copy.appendChild(line);
      } else {
        if (listKind !== kind || !list) {
          list = document.createElement(kind === 'numbered' ? 'OL' : 'UL');
          if (markers[kind]) list.dataset.marker = markers[kind];
          copy.appendChild(list);
          listKind = kind;
        }
        line = document.createElement('LI');
        if (kind === 'checklist') line.dataset.checked = 'false';
        list.appendChild(line);
      }
      if (!spans.length) line.appendChild(document.createElement('BR'));
      for (const [text, marks] of spans) {
        let parent = line;
        for (const name of ['bold', 'italic', 'strikethrough', 'underline']) {
          if (marks.includes(name)) {
            const styled = document.createElement(styles[name]);
            parent.appendChild(styled);
            parent = styled;
          }
        }
        parent.appendChild(document.createTextNode(text));
      }
    }
    const runs = __rt.drawn(copy);
    copy.remove();
    return runs;
  },
};
"""


@dataclass
class Variant:
    name: str
    touch: bool = False
    mac: bool = False
    slow: bool = False


VARIANTS = {
    "mouse": Variant("mouse"),
    "touch": Variant("touch", touch=True),
    "mac": Variant("mac", mac=True),
    "slow": Variant("slow", slow=True),
}


@dataclass
class Scenario:
    name: str
    run: object
    variants: tuple = ("mouse",)
    engines: tuple = ("chromium", "webkit")
    # Whether it starts in a new session, as the first thing done after
    # opening Notes, and not after other scenarios.
    fresh: bool = False
    # Engines in which it fails for a reason that is known and not yet
    # fixed, which the TODO list of ViewWire records: a failure there is
    # reported as known and does not fail the run.
    known: dict = field(default_factory=dict)
    # Whether it is one of the matrix of blocks, which runs only with
    # --matrix.
    matrix: bool = False


SCENARIOS: list = []


def scenario(name, variants=("mouse",), engines=("chromium", "webkit"), fresh=False, known=None, matrix=False):
    """Registers a scenario, run in each of `variants` in each of
    `engines`."""

    def register(run):
        SCENARIOS.append(Scenario(name, run, tuple(variants), tuple(engines), fresh, known or {}, matrix))
        return run

    return register


class Failure(Exception):
    pass


class Editor:
    """A page that shows Notes, and what a person does to its editor."""

    def __init__(self, page, engine, variant, seed):
        self.page = page
        self.engine = engine
        self.variant = variant
        self.seed = seed
        # The Markdown the scenario expects the note to hold now.
        self.expected = None
        self.settles = 0
        self.rebuilds = 0

    # -- The page ---------------------------------------------------------

    def settle(self):
        """Waits until the page has settled, from now."""
        self.settles += 1
        self.page.wait_for_function(
            SETTLED, arg=[QUIET_MS, self.settles], polling=50, timeout=SETTLE_TIMEOUT_MS
        )

    def js(self, name, *args):
        return self.page.evaluate(f"(args) => __rt.{name}(args)", list(args))

    def html(self):
        return self.page.evaluate("() => __rt.editor()?.innerHTML ?? null")

    def markdown(self):
        """The Markdown of the last change that the display sent, which
        is the editor's: no other field is edited."""
        return self.page.evaluate("() => window.__traffic.value")

    def seen(self, counter, count):
        """Waits until the page has seen `count` of `counter`: keys
        released, or presses ended, since it opened."""
        self.page.wait_for_function(
            f"(n) => window.__traffic.{counter} >= n", arg=count, timeout=SETTLE_TIMEOUT_MS
        )

    def counted(self, counter):
        return self.page.evaluate(f"() => window.__traffic.{counter}")

    def log(self):
        """What the page saw and sent last, oldest first."""
        return self.page.evaluate("() => window.__traffic.log")

    def tap_at(self, x, y):
        before = self.counted("pointerups")
        if self.variant.touch:
            self.page.touchscreen.tap(x, y)
        else:
            self.page.mouse.click(x, y)
        self.seen("pointerups", before + 1)

    def open(self, url):
        self.page.goto(url)
        self.page.evaluate("() => { const d = document.getElementById('viewwire-debug'); if (d) d.style.display = 'none'; }")
        self.settle()
        self.tap_at(*NOTES_ICON)
        self.settle()

    def new_note(self):
        """Starts a new note, from wherever Notes is, and waits until its
        editor has the focus."""
        if self.page.evaluate("() => __rt.shown()"):
            self.tap_at(*BACK)
            self.settle()
        self.tap_at(*NEW_NOTE)
        self.page.wait_for_function(
            "() => document.activeElement === __rt.editor()", timeout=SETTLE_TIMEOUT_MS
        )
        self.settle()
        self.opened()
        self.expected = "# "

    # -- What a person does ---------------------------------------------

    def type(self, text, settle=True):
        before = self.counted("keyups")
        self.page.keyboard.type(text, delay=15)
        # Playwright types what no key of a US keyboard makes as text,
        # without keys.
        keys = sum(1 for c in text if c.isascii() and c.isprintable())
        self.seen("keyups", before + keys)
        if settle:
            self.settle()

    def press(self, *keys, settle=True):
        for key in keys:
            before = self.counted("keyups")
            self.page.keyboard.press(key)
            self.seen("keyups", before + len(key.split("+")))
        if settle:
            self.settle()

    def shortcut(self, keys, settle=True):
        """Presses `keys` with the platform's modifier of shortcuts:
        Command on a Mac, Control elsewhere."""
        modifier = "Meta" if self.variant.mac else "Control"
        self.press(f"{modifier}+{keys}", settle=settle)

    def tool(self, name, settle=True):
        """Taps the toolbar's button `name`."""
        self.tap_at(*TOOLS[name])
        if settle:
            self.settle()

    def tap_text(self, text, box=False):
        """Taps the middle of `text`, or the box of the checklist item
        that holds it."""
        x, y = self.js("point", text, box)
        self.tap_at(x, y)
        self.settle()

    def select(self, start, end=None):
        """Selects from the start of `start` to the end of `end`, or
        `start` alone, as a drag over it would."""
        self.js("select", start, end or start)
        self.settle()

    def caret(self, text, after=True):
        """Puts the caret after `text`, or before it."""
        self.js("caret", text, after)
        self.settle()

    def paste(self, text=None, html=None):
        self.js("paste", text, html)
        self.settle()

    # -- Checks -----------------------------------------------------------

    def expect(self, markdown):
        """Checks that the display last gave the app `markdown`, with a
        change, and that it has not built the editor's content from the
        app's text since the note was opened, which would replace what
        was done in it."""
        self.settle()
        got = self.markdown()
        rebuilds = self.counted("rebuilds") - self.rebuilds
        if got != markdown or rebuilds:
            rebuilt = f"; the display rebuilt it {rebuilds} time(s)" if rebuilds else ""
            raise Failure(
                f"expected the Markdown {markdown!r}, the display gave the app {got!r}{rebuilt}; "
                f"the editor holds {self.html()!r}; what happened last: {self.log()}"
            )
        self.expected = markdown

    def expect_shown(self, markdown):
        """Checks that the display last sent `markdown` with any event, as
        it does when the editor takes the focus."""
        self.settle()
        got = self.page.evaluate("() => window.__traffic.shown")
        if got != markdown:
            raise Failure(f"expected the editor to show {markdown!r}, it showed {got!r}: {self.html()!r}")
        self.expected = markdown

    def opened(self):
        """Notes that the editor was built from the app's text just now,
        as when a note is opened."""
        self.rebuilds = self.counted("rebuilds")

    def expect_safe(self):
        unsafe = self.js("unsafe")
        if unsafe:
            raise Failure(f"the editor holds {unsafe}: {self.html()!r}")
        if self.page.evaluate("() => window.__xss"):
            raise Failure("a script of the content ran")

    def expect_kept(self):
        """Closes the note and opens it again, and checks that it holds
        what the scenario expects: the app kept the Markdown, and the
        display built the same from it."""
        if self.expected is None:
            return
        drawn = self.js("drawn")
        self.tap_at(*BACK)
        self.settle()
        self.tap_at(*FIRST_NOTE)
        self.page.wait_for_function("() => __rt.shown()", timeout=SETTLE_TIMEOUT_MS)
        # Focusing the editor makes the display report what it shows.
        self.page.evaluate("() => { window.__traffic.shown = null; }")
        self.tap_at(*EDITOR_END)
        self.settle()
        got = self.page.evaluate("() => window.__traffic.shown")
        if got != self.expected:
            raise Failure(
                f"the note opened again holds {got!r}, not {self.expected!r}: {self.html()!r}; "
                f"what happened last: {self.log()}"
            )
        again = self.js("drawn")
        if again != drawn:
            raise Failure(
                f"the note opened again is drawn otherwise than before it was closed: {again!r}, "
                f"not {drawn!r}; it holds {self.html()!r}"
            )
        self.expect_safe()

    def expect_drawn(self, lines):
        """Checks that the editor draws what the display builds from
        `lines`, as `__rt.reference` takes them: what is drawn is what the
        Markdown says, and a style the Markdown does not hold is not."""
        got = self.js("drawn")
        wanted = self.js("reference", lines)
        if got != wanted:
            raise Failure(
                f"the editor draws {got!r}, and its Markdown {wanted!r}; it holds {self.html()!r}"
            )


# -- Scenarios -------------------------------------------------------------

TAPS = ("mouse", "touch")
RACES = ("mouse", "slow")


@scenario("typing", variants=TAPS)
def _(e):
    e.type("Hello")
    e.press("Enter")
    e.type("World")
    e.expect("# Hello\nWorld")


@scenario("no field's font is under 16 CSS pixels, so iOS Safari does not zoom", fresh=True)
def _(e):
    # iOS Safari zooms the page in on a field whose font is under 16 CSS
    # pixels and stays zoomed; the display lays every control out at 16
    # or more and scales it down. Where 16 comes from is said at
    # LEAST_UNZOOMED_FONT in ViewWire's crates/viewwire-web/src/fields.rs.
    e.type("Title")
    e.press("Enter")
    e.type("Code")
    e.tool("monospaced")
    e.expect("# Title\n```\nCode\n```")
    small = e.page.evaluate(
        """() => [...document.querySelectorAll('input, textarea, [contenteditable], [contenteditable] *')]
            .map(el => [el.tagName, parseFloat(getComputedStyle(el).fontSize)])
            .filter(([, size]) => !(size >= 16))"""
    )
    if small:
        raise AssertionError(f"fonts under 16 CSS pixels: {small}")


@scenario("body after a heading, at the caret", variants=("mouse", "touch", "slow"), fresh=True)
def _(e):
    # The reported bug: in WebKit, a tap on the toolbar took the
    # selection away before the editor lost the focus, as long as the
    # editor had not been touched since the page opened, and the command
    # went to the start of the note.
    e.type("Hello")
    e.press("Enter")
    e.type("World")
    e.tool("heading")
    e.expect("# Hello\n## World")
    e.tool("body")
    e.expect("# Hello\nWorld")
    e.tool("subheading")
    e.expect("# Hello\n### World")
    e.tool("body")
    e.expect("# Hello\nWorld")
    e.tool("monospaced")
    e.expect("# Hello\n```\nWorld\n```")
    e.tool("body")
    e.expect("# Hello\nWorld")


@scenario("a list typed after a toolbar command", variants=("mouse", "touch", "slow"), fresh=True)
def _(e):
    # The other half of the report: after a command, Enter and "- "
    # start a list on the line after the caret's.
    e.type("Hello")
    e.press("Enter")
    e.type("World")
    e.tool("heading")
    e.tool("body")
    e.press("Enter")
    e.type("-")
    e.type(" ")
    e.type("milk")
    e.expect("# Hello\nWorld\n- milk")


def lines(e, *texts):
    """Types the title "T" and then `texts`, a line each."""
    e.type("T")
    for text in texts:
        e.press("Enter")
        e.type(text)


# Typing and Enter.


@scenario("enter after a heading starts body text", variants=TAPS)
def _(e):
    lines(e, "Head")
    e.tool("heading")
    e.press("Enter")
    e.type("body")
    e.expect("# T\n## Head\nbody")


@scenario("enter in a list continues it")
def _(e):
    lines(e, "- a")
    e.press("Enter")
    e.type("b")
    e.expect("# T\n- a\n- b")


@scenario("enter on an empty item ends the list")
def _(e):
    lines(e, "- a")
    e.press("Enter", "Enter")
    e.type("c")
    e.expect("# T\n- a\nc")


@scenario("backspace joins two lines")
def _(e):
    lines(e, "ab", "cd")
    e.caret("cd", after=False)
    e.press("Backspace")
    e.expect("# T\nabcd")


@scenario("empty lines are kept")
def _(e):
    lines(e, "a", "", "b")
    e.expect("# T\na\n\nb")


@scenario("text in other scripts and emoji")
def _(e):
    lines(e, "你好 café 😀 ½")
    e.expect("# T\n你好 café 😀 ½")


@scenario("Markdown typed in body text stays text")
def _(e):
    lines(e, "# no", "**b** and ~~s~~ and `c`", "1) one")
    e.expect("# T\n\\# no\n\\*\\*b\\*\\* and \\~\\~s\\~\\~ and \\`c\\`\n1) one")


# The toolbar's blocks.


@scenario("title, heading, and subheading on a line", variants=TAPS)
def _(e):
    lines(e, "a", "b")
    for tool, prefix in (("title", "# "), ("heading", "## "), ("subheading", "### ")):
        e.tool(tool)
        e.expect(f"# T\na\n{prefix}b")


@scenario("a heading on several lines", variants=TAPS)
def _(e):
    lines(e, "one", "two", "three")
    e.select("one", "two")
    e.tool("heading")
    e.expect("# T\n## one\n## two\nthree")
    e.tool("body")
    e.expect("# T\none\ntwo\nthree")


@scenario("a heading on part of a line is the whole line's")
def _(e):
    lines(e, "World")
    e.select("orl")
    e.tool("heading")
    e.expect("# T\n## World")


@scenario("body on a list item takes it out of the list", variants=TAPS)
def _(e):
    lines(e, "- a", "b")
    e.caret("a")
    e.tool("body")
    e.expect("# T\na\n- b")


def plain(*texts):
    return [(text, frozenset()) for text in texts]


@scenario("a checklist on a title line makes it a checklist item", variants=TAPS)
def _(e):
    # The reported bug: the browser's list command made the list inside
    # the title, drawn as large and bold as the title, and the Markdown
    # an empty title before the item.
    lines(e, "a")
    e.tool("title")
    e.tool("checklist")
    expect_lines(e, [Line("title", plain("T")), Line("checklist", plain("a"))])


@scenario("body on one line of a title of two, then a list, is not bold", variants=TAPS)
def _(e):
    # The reported bug: the browser made one title of the two lines, and
    # body on the second nested a block in it, drawn bold as the title
    # while its Markdown said body text, and bold could not be taken
    # away from it.
    lines(e, "a", "b")
    e.select("a", "b")
    e.tool("title")
    e.caret("b")
    e.tool("body")
    expect_lines(e, [Line("title", plain("T")), Line("title", plain("a")), Line("body", plain("b"))])
    e.tool("bulleted")
    expect_lines(e, [Line("title", plain("T")), Line("title", plain("a")), Line("bulleted", plain("b"))])


@scenario("a title on body text and an item takes the item out of its list", variants=TAPS)
def _(e):
    # Found by the scenarios of four kinds of lines: the lines were
    # taken out of the list the selection started in, and one that
    # started in body text left the list in the title.
    lines(e, "a", "b")
    e.caret("b")
    e.tool("bulleted")
    e.select("a", "b")
    e.tool("title")
    expect_lines(e, [Line("title", plain("T")), Line("title", plain("a")), Line("title", plain("b"))])


@scenario("body on a title, body text, and code keeps their order", variants=TAPS)
def _(e):
    # Found by the scenarios of four kinds of lines: the browser's
    # formatBlock skipped the line of body text and gathered the others
    # into one block where the first was, the code before the body text.
    lines(e, "a", "b", "c")
    e.caret("a")
    e.tool("title")
    e.caret("c")
    e.tool("monospaced")
    e.select("a", "c")
    e.tool("body")
    expect_lines(e, [Line("title", plain("T"))] + [Line("body", plain(text)) for text in "abc"])


@scenario("a heading on a numbered item takes it out of the list")
def _(e):
    lines(e, "1. a")
    e.tool("heading")
    e.expect("# T\n## a")


@scenario("monospaced on several lines is one block")
def _(e):
    lines(e, "x = 1", "y = 2")
    e.select("x = 1", "y = 2")
    e.tool("monospaced")
    e.expect("# T\n```\nx = 1\ny = 2\n```")


@scenario("enter in monospaced stays in it")
def _(e):
    lines(e, "x")
    e.tool("monospaced")
    e.press("End", "Enter")
    e.type("y")
    e.expect("# T\n```\nx\ny\n```")


# The toolbar's styles.

STYLES = (("bold", "**", "**"), ("italic", "*", "*"), ("underline", "<u>", "</u>"), ("strikethrough", "~~", "~~"))


def style_scenario(tool, opener, closer):
    @scenario(f"{tool} on a word", variants=TAPS)
    def _(e):
        lines(e, "a word b")
        e.select("word")
        e.tool(tool)
        e.expect(f"# T\na {opener}word{closer} b")
        e.select("word")
        e.tool(tool)
        e.expect("# T\na word b")


for style in STYLES:
    style_scenario(*style)


@scenario("bold at the caret styles what is typed next")
def _(e):
    lines(e, "a")
    e.tool("bold")
    e.type("b")
    e.expect("# T\na**b**")


@scenario("bold and italic on the same word")
def _(e):
    lines(e, "a word")
    e.select("word")
    e.tool("bold")
    e.select("word")
    e.tool("italic")
    e.expect("# T\na ***word***")


@scenario("a style across two lines")
def _(e):
    lines(e, "one", "two")
    e.select("ne", "tw")
    e.tool("italic")
    e.expect("# T\no*ne*\n*tw*o")


# The toolbar's lists.

LISTS = (("bulleted", "* "), ("dashed", "- "), ("numbered", "1. "), ("checklist", "- [ ] "))


def list_scenario(tool, prefix):
    @scenario(f"a {tool} list from a line, and back", variants=TAPS)
    def _(e):
        lines(e, "a")
        e.tool(tool)
        e.expect(f"# T\n{prefix}a")
        e.tool(tool)
        e.expect("# T\na")


for kind in LISTS:
    list_scenario(*kind)


@scenario("a numbered list of several lines")
def _(e):
    lines(e, "a", "b", "c")
    e.select("a", "c")
    e.tool("numbered")
    e.expect("# T\n1. a\n2. b\n3. c")


@scenario("a dashed list becomes bulleted")
def _(e):
    lines(e, "- a")
    e.tool("bulleted")
    e.expect("# T\n* a")


@scenario("one item of a list becomes a checklist item")
def _(e):
    lines(e, "- a", "b", "c")
    e.caret("b")
    e.tool("checklist")
    e.expect("# T\n- a\n- [ ] b\n- c")


@scenario("indent and outdent from the toolbar", variants=TAPS)
def _(e):
    lines(e, "- a", "b")
    e.tool("indent")
    e.expect("# T\n- a\n  - b")
    e.tool("outdent")
    e.expect("# T\n- a\n- b")


@scenario("tab and shift-tab nest a list item")
def _(e):
    lines(e, "1. a", "b", "c")
    e.caret("b")
    e.press("Tab")
    e.expect("# T\n1. a\n  1. b\n2. c")
    e.press("Shift+Tab")
    e.expect("# T\n1. a\n2. b\n3. c")


@scenario("a new item after a checked one starts unchecked", variants=TAPS)
def _(e):
    lines(e, "a")
    e.tool("checklist")
    e.tap_text("a", box=True)
    e.expect("# T\n- [x] a")
    e.caret("a")
    e.press("Enter")
    e.type("b")
    e.expect("# T\n- [x] a\n- [ ] b")


@scenario("a tap on a checklist box checks and unchecks it", variants=TAPS)
def _(e):
    lines(e, "a")
    e.tool("checklist")
    e.tap_text("a", box=True)
    e.expect("# T\n- [x] a")
    e.tap_text("a", box=True)
    e.expect("# T\n- [ ] a")


# Undo and redo.


@scenario("undo and redo a heading", variants=TAPS)
def _(e):
    lines(e, "a")
    e.tool("heading")
    e.expect("# T\n## a")
    e.tool("undo")
    e.expect("# T\na")
    e.tool("redo")
    e.expect("# T\n## a")


@scenario(
    "undo a list made from typed Markdown",
    known={"webkit": "redo after undoing a list made from typed Markdown leaves both the list and the Markdown"},
)
def _(e):
    lines(e, "a")
    # A tap ends the run of typing that one undo takes back.
    e.tap_text("a")
    e.press("End", "Enter")
    e.type("-")
    e.type(" ")
    e.expect("# T\na\n- ")
    e.tool("undo")
    # WebKit takes back the typing on the line with the list, Chromium
    # the list.
    e.expect("# T\na\n" if e.engine == "chromium" else "# T\na")
    e.tool("redo")
    e.expect("# T\na\n- ")


# Lists from Markdown typed at the start of a line.

TYPED = (("- ", "- "), ("* ", "* "), ("1. ", "1. "), ("12. ", "1. "))


def typed_scenario(typed, prefix):
    @scenario(f"typing {typed!r} at the start of a line makes a list")
    def _(e):
        lines(e, typed + "milk")
        e.expect(f"# T\n{prefix}milk")


for pair in TYPED:
    typed_scenario(*pair)


@scenario("a dash and a space typed one at a time", variants=("mouse", "touch", "slow"))
def _(e):
    lines(e, "-")
    e.type(" ")
    e.type("milk")
    e.press("Enter")
    e.type("eggs")
    e.expect("# T\n- milk\n- eggs")


@scenario("a dash in the middle of a line stays text")
def _(e):
    lines(e, "a - b", "c * d", "e 1. f")
    e.expect("# T\na - b\nc \\* d\ne 1. f")


@scenario("a dash typed in a heading or code stays text")
def _(e):
    lines(e, "x")
    e.tool("heading")
    e.press("Enter")
    e.tool("heading")
    e.type("- h")
    e.press("Enter")
    e.tool("monospaced")
    e.type("- c")
    e.expect("# T\n## x\n## - h\n```\n- c\n```")


@scenario("a dash typed before the text of a line")
def _(e):
    lines(e, "milk")
    e.caret("milk", after=False)
    e.type("- ")
    e.expect("# T\n- milk")


# Keyboard shortcuts: Apple Notes' on a Mac, with Command, and the same
# with Control elsewhere.

SHORTCUTS = ("mouse", "mac")


@scenario("shortcuts of the blocks", variants=SHORTCUTS)
def _(e):
    lines(e, "a")
    for keys, prefix in (("Shift+T", "# "), ("Shift+H", "## "), ("Shift+J", "### "), ("Shift+B", "")):
        e.shortcut(keys)
        e.expect(f"# T\n{prefix}a")
    e.shortcut("Shift+M")
    e.expect("# T\n```\na\n```")


@scenario("shortcuts of the styles", variants=SHORTCUTS)
def _(e):
    lines(e, "a word b")
    for keys, opener, closer in (("b", "**", "**"), ("i", "*", "*"), ("u", "<u>", "</u>")):
        e.select("word")
        e.shortcut(keys)
        e.expect(f"# T\na {opener}word{closer} b")
        e.select("word")
        e.shortcut(keys)
        e.expect("# T\na word b")


@scenario("shortcuts of the lists", variants=SHORTCUTS)
def _(e):
    lines(e, "a")
    for keys, prefix in (
        ("Shift+Digit7", "* "),
        ("Shift+Digit8", "- "),
        ("Shift+Digit9", "1. "),
        ("Shift+L", "- [ ] "),
    ):
        e.shortcut(keys)
        e.expect(f"# T\n{prefix}a")


@scenario("shortcuts that check and nest items", variants=SHORTCUTS)
def _(e):
    lines(e, "a")
    e.tool("checklist")
    e.press("End", "Enter")
    e.type("b")
    e.shortcut("Shift+U")
    e.expect("# T\n- [ ] a\n- [x] b")
    e.shortcut("BracketRight")
    e.expect("# T\n- [ ] a\n  - [x] b")
    e.shortcut("BracketLeft")
    e.expect("# T\n- [ ] a\n- [x] b")


@scenario("shortcuts that move an item", variants=SHORTCUTS)
def _(e):
    lines(e, "- a", "b", "c")
    move = "Control+Meta" if e.variant.mac else "Alt+Shift"
    e.press(f"{move}+ArrowUp")
    e.expect("# T\n- a\n- c\n- b")
    e.caret("a")
    e.press(f"{move}+ArrowDown")
    e.expect("# T\n- c\n- a\n- b")


# Pasting, and what must never become markup.


@scenario("pasted text is inserted as text")
def _(e):
    lines(e, "a")
    e.paste(text="pasted")
    e.expect("# T\napasted")


@scenario("pasted HTML gives its text only")
def _(e):
    lines(e, "a")
    e.paste(text="bold", html='<b onclick="alert(1)">bold</b><script>alert(1)</script><img src=x onerror=alert(1)>')
    e.expect("# T\nabold")
    e.expect_safe()


@scenario("pasted markup as text stays text")
def _(e):
    lines(e, "")
    e.paste(text='<img src=x onerror="alert(1)"><script>alert(1)</script>')
    e.expect('# T\n\\<img src=x onerror="alert(1)">\\<script>alert(1)\\</script>')
    e.expect_safe()


@scenario("pasted Markdown stays text")
def _(e):
    lines(e, "")
    e.paste(text="**x** - [ ] y")
    e.expect("# T\n\\*\\*x\\*\\* - [ ] y")


@scenario("typed markup stays text")
def _(e):
    lines(e, "<u>u</u> <b>b</b> <a href='javascript:alert(1)'>x</a>")
    e.expect("# T\n\\<u>u\\</u> \\<b>b\\</b> \\<a href='javascript:alert(1)'>x\\</a>")
    e.expect_safe()


@scenario("a drop is refused")
def _(e):
    lines(e, "a")
    refused = e.page.evaluate(
        """() => {
          const data = new DataTransfer();
          data.setData('text/html', '<img src=x onerror=alert(1)>');
          const event = new DragEvent('drop', { dataTransfer: data, bubbles: true, cancelable: true });
          return !__rt.editor().dispatchEvent(event);
        }"""
    )
    if not refused:
        raise Failure("the editor took a drop")
    e.expect("# T\na")
    e.expect_safe()


# Notes, the toolbar, and the focus.


@scenario("switching notes keeps each note's text", variants=TAPS)
def _(e):
    lines(e, "first")
    e.expect("# T\nfirst")
    e.new_note()
    e.type("U")
    e.press("Enter")
    e.type("second")
    e.expect("# U\nsecond")
    # The note changed last is at the top of the list.
    open_second(e)
    e.expect_shown("# T\nfirst")
    e.press("Enter")
    e.type("more")
    e.expect("# T\nfirst\nmore")
    open_second(e)
    e.expect_shown("# U\nsecond")
    e.tool("heading")
    e.expect("# U\n## second")


def open_second(e):
    """Opens the second note of the list, and taps its end."""
    e.tap_at(*BACK)
    e.settle()
    e.tap_at(*SECOND_NOTE)
    e.settle()
    e.opened()
    e.tap_at(*EDITOR_END)


@scenario("a tap on the toolbar between its buttons keeps the selection", variants=TAPS)
def _(e):
    lines(e, "a", "b")
    e.caret("a")
    e.tap_at(*TOOLBAR_GAP)
    e.settle()
    e.tool("heading")
    e.expect("# T\n## a\nb")


@scenario("a tool tapped after the editor lost the focus formats the note without it", variants=TAPS)
def _(e):
    # Formatting needs no keyboard: on an iPad, dismissing the on-screen
    # keyboard takes the focus from the editor without a press, and a
    # tool tapped then formats the note where its selection was, and
    # leaves the focus out of the editor, so that no keyboard comes up.
    lines(e, "a", "b")
    e.caret("a")
    e.page.evaluate("() => __rt.editor().blur()")
    e.settle()
    for tool, expected in (("heading", "# T\n## a\nb"), ("body", None), ("checklist", "# T\n- [ ] a\nb")):
        e.tool(tool)
        if expected:
            e.expect(expected)
        if e.page.evaluate("() => document.activeElement === __rt.editor()"):
            raise Failure(f"{tool} gave the editor the focus; what happened last: {e.log()}")


# What the display draws of the editor's selection while the editor has
# not the focus: the text of each range of its gray highlights, and the
# gray caret's box on the screen, left, top, and height, if it is drawn.
UNFOCUSED = """() => {
  const ranges = [];
  for (const name of ['viewwire-unfocused-light', 'viewwire-unfocused-dark']) {
    for (const range of CSS.highlights.get(name) ?? []) ranges.push(range.toString());
  }
  const overlay = document.querySelector('.viewwire-rich-unfocused');
  const caret = overlay?.querySelector('.viewwire-rich-caret');
  const drawn = !!caret && getComputedStyle(overlay).display !== 'none'
    && getComputedStyle(caret).display !== 'none';
  const box = drawn ? caret.getBoundingClientRect() : null;
  return {
    focused: document.activeElement === __rt.editor(),
    ranges,
    caret: box && [box.left, box.top, box.height],
  };
}"""

# How far, in CSS pixels, the gray caret may be from where the browser
# puts the real one: less than one, picked to allow for rounding of the
# field's transform.
CARET_SLACK = 1.0


def unfocused(e):
    """What the display draws of the editor's selection out of focus,
    checked to be drawn only then."""
    got = e.page.evaluate(UNFOCUSED)
    if got["focused"] and (got["ranges"] or got["caret"]):
        raise Failure(f"the editor has the focus, and its selection is still drawn in gray: {got}")
    return got


@scenario("a selection out of focus is drawn in gray, and a tool applies to it", variants=TAPS)
def _(e):
    # macOS draws the selection of a window not in front in gray; an
    # iPad draws none outside the field with the focus, where a tool of
    # the toolbar still applies.
    lines(e, "a word b")
    e.select("word")
    e.tap_at(*TOOLBAR_GAP)
    e.settle()
    got = unfocused(e)
    if got["focused"] or got["ranges"] != ["word"] or got["caret"]:
        raise Failure(f"expected 'word' in gray with the editor unfocused, got {got}: {e.html()!r}")
    # Notes gives the focus back to an editor that was edited when the
    # toolbar was pressed, which takes the gray away.
    e.tool("bold")
    e.expect("# T\na **word** b")
    unfocused(e)
    # Dismissing an iPad's on-screen keyboard takes the focus without a
    # press, and a tool then leaves the editor without it.
    e.select("word")
    e.page.evaluate("() => __rt.editor().blur()")
    e.settle()
    e.tool("italic")
    e.expect("# T\na ***word*** b")
    got = unfocused(e)
    if got["focused"] or got["ranges"] != ["word"]:
        raise Failure(f"expected 'word' still in gray after italic, got {got}: {e.html()!r}")
    e.tap_text("b")
    got = unfocused(e)
    if not got["focused"]:
        raise Failure(f"a tap on the text did not focus the editor: {got}")


@scenario("a caret out of focus is drawn as a gray line, where a tool applies", variants=TAPS)
def _(e):
    lines(e, "a", "b")
    e.caret("a")
    where = e.page.evaluate(
        "() => { const r = getSelection().getRangeAt(0).getBoundingClientRect(); return [r.left, r.top, r.height]; }"
    )
    e.tap_at(*TOOLBAR_GAP)
    e.settle()
    got = unfocused(e)
    if got["focused"] or got["ranges"] or not got["caret"]:
        raise Failure(f"expected a gray caret with the editor unfocused, got {got}: {e.html()!r}")
    if any(abs(a - b) > CARET_SLACK for a, b in zip(got["caret"], where)):
        raise Failure(f"the gray caret is at {got['caret']}, the caret was at {where}")
    e.tool("heading")
    e.expect("# T\n## a\nb")
    unfocused(e)


@scenario("the editor stays over its place when the page scrolls", variants=TAPS)
def _(e):
    # With its on-screen keyboard, iOS Safari scrolls the page to show the
    # focused field, which draws nothing and calls no frame of the
    # display's: the control must move with the canvas by itself. The
    # page is made taller than the window, with the canvas kept at its
    # size, and scrolled as Safari does.
    lines(e, "a")
    offset = """() => {
      const canvas = document.getElementById('viewwire').getBoundingClientRect();
      const editor = __rt.editor().getBoundingClientRect();
      return [editor.left - canvas.left, editor.top - canvas.top, scrollY];
    }"""
    e.page.evaluate("""() => {
      const canvas = document.getElementById('viewwire');
      canvas.style.height = canvas.getBoundingClientRect().height + 'px';
      document.body.style.height = '200%';
    }""")
    e.settle()
    try:
        before = e.page.evaluate(offset)
        # The amount is any that the page can scroll by.
        at_once = e.page.evaluate(f"() => {{ scrollTo(0, 150); return ({offset})(); }}")
        e.page.wait_for_timeout(QUIET_MS)
        later = e.page.evaluate(offset)
    finally:
        e.page.evaluate("""() => {
          scrollTo(0, 0);
          document.body.style.height = '';
          document.getElementById('viewwire').style.height = '';
        }""")
        e.settle()
    if at_once[2] == 0:
        raise Failure("the page did not scroll")
    for when, got in (("at once", at_once), ("later", later)):
        if abs(got[0] - before[0]) > 1 or abs(got[1] - before[1]) > 1:
            raise Failure(
                f"the editor moved off its place on the canvas {when} after the page scrolled: "
                f"from {before[:2]} to {got[:2]}"
            )
    if e.page.evaluate("() => document.activeElement !== __rt.editor()"):
        raise Failure("the editor lost the focus")
    e.type("b")
    e.expect("# T\nab")


@scenario("a command after a tap in the text", variants=TAPS)
def _(e):
    lines(e, "one", "two")
    e.tap_text("one")
    e.tool("subheading")
    e.expect("# T\n### one\ntwo")
    e.tap_text("two")
    e.tool("dashed")
    e.expect("# T\n### one\n- two")


@scenario("commands from the toolbar one after another", variants=TAPS)
def _(e):
    lines(e, "a")
    for tool, expected in (
        ("bold", None),
        ("heading", None),
        ("body", None),
        ("checklist", "# T\n- [ ] a"),
        ("indent", None),
        ("outdent", "# T\n- [ ] a"),
        ("numbered", "# T\n1. a"),
        ("monospaced", "# T\n```\na\n```"),
        ("title", "# T\n# a"),
    ):
        e.tool(tool)
        if expected:
            e.expect(expected)


# A model of a note's lines, their blocks and styles, from which the
# scenarios that change blocks expect the Markdown and what is drawn.

# The blocks, as the toolbar names them, and what each line of one
# starts with in Markdown; a monospaced line is fenced instead.
BLOCKS = {
    "title": "# ",
    "heading": "## ",
    "subheading": "### ",
    "body": "",
    "monospaced": None,
    "bulleted": "* ",
    "dashed": "- ",
    "numbered": "1. ",
    "checklist": "- [ ] ",
}
LIST_BLOCKS = ("bulleted", "dashed", "numbered", "checklist")
STYLE_OPENERS = {name: (opener, closer) for name, opener, closer in STYLES}
# The shortcuts of the mac variant, with Command; strikethrough has none.
SHORTCUT_KEYS = {
    "title": "Shift+T",
    "heading": "Shift+H",
    "subheading": "Shift+J",
    "body": "Shift+B",
    "monospaced": "Shift+M",
    "checklist": "Shift+L",
    "bulleted": "Shift+Digit7",
    "dashed": "Shift+Digit8",
    "numbered": "Shift+Digit9",
    "bold": "b",
    "italic": "i",
    "underline": "u",
}


def block_after(kind, tool):
    """What a line of `kind` becomes when `tool` is applied to it: a list
    applied to its own kind takes the line out of it, as in Apple Notes;
    any other block replaces the one the line has, since a line is one
    block, so a heading is no list item."""
    return "body" if tool == kind and tool in LIST_BLOCKS else tool


@dataclass
class Line:
    """A line of the matrix's note, as the scenario expects it: its
    block and its runs of text, each with the set of its styles."""

    kind: str
    spans: list

    def styled(self):
        """The line, with no style if it is monospaced: Markdown's code
        holds none, so a monospaced line drops its styles."""
        if self.kind == "monospaced":
            return [(text, frozenset()) for text, _ in self.spans]
        return self.spans


def note_markdown(lines):
    """The Markdown of `lines`, as rich.rs writes it: a fence around each
    run of monospaced lines, and numbers that restart after another
    block."""
    out = []
    number = 0
    for index, line in enumerate(lines):
        code = line.kind == "monospaced"
        before = index > 0 and lines[index - 1].kind == "monospaced"
        if before and not code:
            out.append("```")
        if code and not before:
            out.append("```")
        number = number + 1 if line.kind == "numbered" else 0
        text = ""
        for run, marks in line.styled():
            # The matrix styles a run with one style at a time.
            opener, closer = ("", "")
            for name in marks:
                opener, closer = STYLE_OPENERS[name]
            text += opener + run + closer
        if code:
            out.append(text)
        elif line.kind == "numbered":
            out.append(f"{number}. {text}")
        else:
            out.append(BLOCKS[line.kind] + text)
    if lines and lines[-1].kind == "monospaced":
        out.append("```")
    return "\n".join(out)


def command(e, name):
    """Gives the editor the command `name`, as the variant does: with the
    toolbar, by the pointer or a finger, or with the keyboard's
    shortcut, where there is one."""
    if e.variant.mac and name in SHORTCUT_KEYS:
        e.shortcut(SHORTCUT_KEYS[name])
    else:
        e.tool(name)


def expect_lines(e, lines):
    e.expect(note_markdown(lines))
    e.expect_drawn([[line.kind, [[t, sorted(m)] for t, m in line.styled() if t]] for line in lines])


# The matrix: every block of the toolbar changed into every other, with
# a style on part of the line across the change, and back; and the same
# on one line of two made one block at once, which the browser joins.


def matrix_scenario(start, target, style):
    """A line made `start`, a word of it styled, the line changed to
    `target`, the style toggled, and the line changed back to `start`;
    after each step, the Markdown and what is drawn are checked."""

    @scenario(f"matrix: {start} to {target}, with {style}", variants=("mouse", "touch", "mac"), matrix=True)
    def _(e):
        lines(e, "x y")
        line = Line("body", [("x ", frozenset()), ("y", frozenset())])
        model = [Line("title", [("T", frozenset())]), line]
        for step in (start, style, target, style, start):
            if step == style:
                e.select("y")
                command(e, step)
                # A style applies where the line can show it and has it
                # not already: never in code, and bold not in a heading.
                heading = line.kind in ("title", "heading", "subheading")
                if line.kind != "monospaced" and not (heading and style == "bold"):
                    plain, (text, marks) = line.spans
                    line.spans = [plain, (text, marks ^ {style})]
            else:
                e.caret("y")
                command(e, step)
                line.kind = block_after(line.kind, step)
                line.spans = line.styled()
            expect_lines(e, model)


# The styles take turns, so that each meets every block as the one a
# line starts in and the one it is changed to.
for row, block in enumerate(BLOCKS):
    for column, other in enumerate(BLOCKS):
        matrix_scenario(block, other, STYLES[(row + column) % len(STYLES)][0])


def two_lines_scenario(start, target):
    """Two lines made `start` together, which the browser makes one
    block of, then `target` on the second, then on the first, and both
    made `start` again together; after each step, the Markdown and what
    is drawn are checked."""

    @scenario(f"two lines: {start}, then {target} on one", matrix=True)
    def _(e):
        lines(e, "a", "b")
        first, second = Line("body", [("a", frozenset())]), Line("body", [("b", frozenset())])
        model = [Line("title", [("T", frozenset())]), first, second]

        def both(tool):
            # A list on lines all of it takes them out of it; anything
            # else makes them all what it says.
            kind = block_after(first.kind, tool) if first.kind == second.kind else tool
            first.kind = second.kind = kind

        for where, tool in (("both", start), (second, target), (first, target), ("both", start)):
            if where == "both":
                e.select("a", "b")
                command(e, tool)
                both(tool)
            else:
                e.caret(where.spans[0][0])
                command(e, tool)
                where.kind = block_after(where.kind, tool)
            expect_lines(e, model)


for block in BLOCKS:
    for other in BLOCKS:
        two_lines_scenario(block, other)


def mixed_lines_scenario(tool):
    """Four lines of four kinds, a title, body text with a bold word, a
    bulleted item, and code, selected together and given `tool` twice;
    after each step, the Markdown and what is drawn are checked. Unlike
    the matrix, these run without --matrix: a selection across blocks of
    several kinds is the one case the matrix leaves out."""

    @scenario(f"lines of four kinds, then {tool} on all")
    def _(e):
        lines(e, "aa", "bb cc", "dd", "ee")
        model = [
            Line("title", plain("T")),
            Line("body", plain("aa")),
            Line("body", [("bb ", frozenset()), ("cc", frozenset({"bold"}))]),
            Line("body", plain("dd")),
            Line("body", plain("ee")),
        ]
        e.select("cc")
        command(e, "bold")
        for text, kind in (("aa", "title"), ("dd", "bulleted"), ("ee", "monospaced")):
            e.caret(text)
            command(e, kind)
            line = next(line for line in model if line.spans[0][0] == text)
            line.kind = kind
        expect_lines(e, model)
        for _ in range(2):
            e.select("aa", "ee")
            command(e, tool)
            # A list on lines all of it takes them out of it; anything
            # else makes them all what it says.
            changed = model[1:]
            same = all(line.kind == tool for line in changed)
            for line in changed:
                line.kind = block_after(line.kind, tool) if same else tool
                line.spans = line.styled()
            expect_lines(e, model)


for block in BLOCKS:
    mixed_lines_scenario(block)


# Races: what is done faster than the app answers. The slow variant
# delays each message.


@scenario("toolbar taps faster than the app answers", variants=RACES)
def _(e):
    lines(e, "a")
    e.tool("heading", settle=False)
    e.tool("body", settle=False)
    e.tool("subheading", settle=False)
    e.expect("# T\n### a")


@scenario("fast typing is kept whole", variants=RACES)
def _(e):
    e.type("Groceries", settle=False)
    e.press("Enter", settle=False)
    e.type("- milk", settle=False)
    e.press("Enter", settle=False)
    e.type("eggs and bread, and a long line to type quickly", settle=False)
    e.expect("# Groceries\n- milk\n- eggs and bread, and a long line to type quickly")


@scenario("typing right after a toolbar command", variants=RACES)
def _(e):
    lines(e, "a")
    e.tool("heading", settle=False)
    # The command gives the editor the focus back; keys typed before it
    # does go to the app, as on a device.
    e.page.wait_for_function("() => document.activeElement === __rt.editor()")
    e.type("bc", settle=False)
    e.press("Enter", settle=False)
    e.type("d")
    e.expect("# T\n## abc\nd")


@scenario("typing at once after a toolbar command", variants=("mouse", "touch", "slow"))
def _(e):
    # The keys come before the app has given the editor the focus back:
    # the display holds them until it does, and then they follow the
    # command, in order.
    lines(e, "a")
    e.tool("heading", settle=False)
    e.type("bc", settle=False)
    e.press("Enter", settle=False)
    e.type("d")
    e.expect("# T\n## abc\nd")


@scenario("a note typed with toolbar taps in between and no wait", variants=TAPS)
def _(e):
    # The demo clip's note, which lost the first key after each tap. Not
    # in the slow variant, and a tool tapped after another waits until the
    # first gave the editor the focus back: keys typed between two tools
    # tapped before the first is answered come before the second's
    # command, as crates/viewwire-web/src/held.rs in ViewWire says.
    back = "() => document.activeElement === __rt.editor()"
    e.type("Trip", settle=False)
    e.press("Enter", settle=False)
    e.type("Flight ", settle=False)
    e.tool("bold", settle=False)
    e.type("Friday", settle=False)
    e.page.wait_for_function(back)
    e.tool("bold", settle=False)
    e.press("Enter", settle=False)
    e.type("Before I go", settle=False)
    e.tool("heading", settle=False)
    e.press("Enter", settle=False)
    e.type("- Passport", settle=False)
    e.press("Enter", settle=False)
    e.type("Charger", settle=False)
    e.press("Enter", settle=False)
    e.press("Enter", settle=False)
    e.type("Packing", settle=False)
    e.tool("heading", settle=False)
    e.press("Enter", settle=False)
    e.page.wait_for_function(back)
    e.tool("checklist", settle=False)
    e.type("Jacket", settle=False)
    e.press("Enter", settle=False)
    e.type("Camera")
    e.expect(
        "# Trip\nFlight **Friday**\n## Before I go\n- Passport\n- Charger\n"
        "## Packing\n- [ ] Jacket\n- [ ] Camera"
    )


@scenario("typing at once after New Note", variants=("mouse", "touch", "slow"))
def _(e):
    # New Note gives the new note's editor the focus, a round trip later:
    # what is typed before then goes into it.
    if e.page.evaluate("() => __rt.shown()"):
        e.tap_at(*BACK)
        e.settle()
    # The editor is built once, from the new note's text, before the keys
    # typed meanwhile go into it.
    e.rebuilds = e.counted("rebuilds") + 1
    e.tap_at(*NEW_NOTE)
    e.type("Trip", settle=False)
    e.press("Enter", settle=False)
    e.type("Tokyo")
    e.expect("# Trip\nTokyo")


@scenario("a note closed right after typing", variants=RACES)
def _(e):
    lines(e, "milk")
    # The display reports an edit at its next frame, and the tap on Back
    # at once: the edit must reach the app before the tap closes the note.
    # Back is tapped without waiting for the page to have the key, which
    # waits for a frame.
    e.page.keyboard.type("s")
    e.expected = "# T\nmilks"
    e.expect_kept()


# -- Running ---------------------------------------------------------------


@dataclass
class Result:
    engine: str
    variant: str
    name: str
    error: str | None
    seconds: float
    # Why a failure was expected, if it was.
    known: str | None = None


def run_all(url, engines, scenarios, seed, out):
    results = []
    with sync_playwright() as playwright:
        for engine in engines:
            # The GPU's flags are Chromium's: WebKit draws as it always does.
            flags = browser_flags.chromium_flags([]) if engine == "chromium" else []
            browser = getattr(playwright, engine).launch(args=flags)
            try:
                for variant in VARIANTS.values():
                    chosen = [
                        s for s in scenarios if variant.name in s.variants and engine in s.engines
                    ]
                    if chosen:
                        results += run_variant(browser, engine, variant, chosen, url, seed, out)
            finally:
                browser.close()
    return results


def run_variant(browser, engine, variant, scenarios, url, seed, out):
    results = []
    page = None
    editor = None
    for index, chosen in enumerate(scenarios):
        if chosen.fresh and page is not None:
            page.context.close()
            page = None
        if page is None:
            page, editor = open_page(browser, engine, variant, url, seed + index)
        start = time.monotonic()
        error = None
        try:
            editor.new_note()
            chosen.run(editor)
            editor.expect_kept()
        except (Failure, PlaywrightError, AssertionError) as failure:
            error = str(failure).splitlines()[0] if isinstance(failure, PlaywrightError) else str(failure)
            shot = out / f"{engine}-{variant.name}-{slug(chosen.name)}.png"
            with contextlib.suppress(PlaywrightError):
                shot.parent.mkdir(parents=True, exist_ok=True)
                page.screenshot(path=shot)
            # The next scenario starts from a new session.
            with contextlib.suppress(PlaywrightError):
                page.context.close()
            page = None
        result = Result(
            engine, variant.name, chosen.name, error, time.monotonic() - start, chosen.known.get(engine)
        )
        report(result)
        results.append(result)
    if page is not None:
        page.context.close()
    return results


def open_page(browser, engine, variant, url, seed):
    context = browser.new_context(viewport=VIEWPORT, has_touch=variant.touch)
    page = context.new_page()
    params = {"mac": variant.mac, "seed": seed}
    if variant.slow:
        params.update(up=SLOW_UP_MS, down=SLOW_DOWN_MS)
        if engine == "chromium":
            session = context.new_cdp_session(page)
            session.send("Emulation.setCPUThrottlingRate", {"rate": SLOW_CPU})
    page.add_init_script(f"window.__richText = {json.dumps(params)};{INIT}")
    page.add_init_script(HELPERS)
    editor = Editor(page, engine, variant, seed)
    editor.open(url)
    return page, editor


def report(result):
    if result.error is None:
        status = "ok  "
    elif result.known:
        status = "KNOWN"
    else:
        status = "FAIL"
    print(f"{status} {result.engine:8} {result.variant:5} {result.name} ({result.seconds:.1f} s)", flush=True)
    if result.error is not None:
        print(f"     {result.error}", flush=True)
    elif result.known:
        print(f"     passed, though it is known to fail: {result.known}", flush=True)


def slug(name):
    return "".join(c if c.isalnum() else "-" for c in name.lower()).strip("-")


# -- The system ------------------------------------------------------------


def build(local):
    print("==> building the world without the ports", flush=True)
    command = ["./scripts/make-world.sh", "--without-ports"] + (["--local"] if local else [])
    subprocess.run(command, cwd=ROOT, check=True)


@contextlib.contextmanager
def server():
    """The system built in out/, on a free port, with the launcher app."""
    port = free_port()
    command = [
        str(ROOT / "out" / "bin" / "wireos-server"),
        "--listen",
        f"127.0.0.1:{port}",
        "--web-dir",
        str(ROOT / "out" / "web"),
        "--cache-dir",
        str(ROOT / "out" / "cache"),
    ]
    environment = {key: value for key, value in os.environ.items() if key != "WIREOS_HOME"}
    process = subprocess.Popen(
        delegated(command), env=environment, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
    )
    url = f"http://127.0.0.1:{port}"
    try:
        wait_until_served(url + "/")
        yield url
    finally:
        process.terminate()
        process.wait()


def delegated(command):
    """`command`, in a scope of the user's systemd manager with its cgroup
    delegated, where the server limits each app; or as it is, where
    WIREOS_LIMITS=none says to run the apps without limits."""
    if os.environ.get("WIREOS_LIMITS") == "none":
        return command
    return ["systemd-run", "--user", "--scope", "--quiet", "--collect", "-p", "Delegate=yes", *command]


def free_port():
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


def wait_until_served(url, timeout_s=30):
    deadline = time.monotonic() + timeout_s
    while True:
        try:
            with urllib.request.urlopen(url) as response:
                if response.status == 200:
                    return
        except OSError:
            pass
        if time.monotonic() > deadline:
            raise SystemExit(f"{url} was not served within {timeout_s} s")
        time.sleep(0.2)


def main():
    parser = argparse.ArgumentParser(
        description=__doc__.split("\n\n")[0],
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument(
        "--engine", action="append", choices=("chromium", "webkit"), help="test only in this browser (repeatable)"
    )
    parser.add_argument("--variant", action="append", choices=VARIANTS, help="run only this variant (repeatable)")
    parser.add_argument("-k", dest="match", action="append", help="run only scenarios whose name has this (repeatable)")
    parser.add_argument("--list", action="store_true", help="list the scenarios and their variants")
    parser.add_argument(
        "--matrix",
        action="store_true",
        help="also run the matrix of every block changed into every other, which takes hours",
    )
    parser.add_argument("--seed", type=int, default=1, help="seed of the slow variant's delays")
    parser.add_argument("--local", action="store_true", help="build the checkouts under world/ as they are")
    parser.add_argument("--no-build", action="store_true", help="use the existing build in out/")
    parser.add_argument("--url", help="test the server at URL, which runs already; builds nothing")
    parser.add_argument("--out", type=Path, default=ROOT / "out" / "rich-text", help="where screenshots of failures go")
    args = parser.parse_args()

    scenarios = [
        s
        for s in SCENARIOS
        if (args.matrix or not s.matrix)
        and (not args.match or any(m.lower() in s.name.lower() for m in args.match))
    ]
    if args.variant:
        scenarios = [
            dataclasses.replace(s, variants=tuple(v for v in s.variants if v in args.variant))
            for s in scenarios
        ]
        scenarios = [s for s in scenarios if s.variants]
    engines = args.engine or ["chromium", "webkit"]
    if args.list:
        for s in scenarios:
            print(f"{s.name}: {', '.join(s.variants)}; {', '.join(e for e in s.engines if e in engines)}")
        return
    if not scenarios:
        raise SystemExit("no scenario matches")

    start = time.monotonic()
    if args.url:
        results = run_all(args.url.rstrip("/"), engines, scenarios, args.seed, args.out)
    else:
        if not args.no_build:
            build(args.local)
        with server() as url:
            results = run_all(url, engines, scenarios, args.seed, args.out)

    failed = [r for r in results if r.error is not None and not r.known]
    known = [r for r in results if r.error is not None and r.known]
    minutes, seconds = divmod(int(time.monotonic() - start), 60)
    print()
    passed = len(results) - len(failed) - len(known)
    print(f"{passed} of {len(results)} passed in {minutes} min {seconds} s.")
    for r in known:
        print(f"  known: {r.engine} {r.variant} {r.name}: {r.known}")
    if failed:
        print("Failed:")
        for r in failed:
            print(f"  {r.engine} {r.variant} {r.name}: {r.error}")
        print(f"Screenshots of the failures are in {args.out}.")
        sys.exit(1)


if __name__ == "__main__":
    main()

# Experiment: the scripts' Chromium on a GPU

**Done:** 2027-01-02\
**For:** `WIREOS_BROWSER_GPU=1`, which has the scripts' Chromium draw with
the machine's GPU instead of SwiftShader (`scripts/browser.py`,
[Building and running](../building-and-running.md)). The open
questions were whether it works at all on a server's GPU, how much
faster it is, and whether the two renderers' screenshots still compare
equal.

## The machine

A Google Compute Engine VM with one NVIDIA L4 (24 GB), Debian 13, and
NVIDIA's `nvidia-open` driver from NVIDIA's own apt repository; Debian's
packaged driver did not build for the kernel then current. Chromium is
Playwright's, in the headless shell that the scripts launch by default.

Two things had to be true before Chromium drew on the GPU:

- **A kernel with DRM.** Debian's `cloud-amd64` kernel is built without
  DRM, so NVIDIA's `nvidia-drm` module builds as an empty stub and there
  is no `/dev/dri`, and Chromium drew no WebGPU. Debian's standard
  `amd64` kernel has DRM;
  with it, `/dev/dri/card0` and `renderD128` appear and the GPU process
  starts. The user need not be in the `render` group.
- **The headless shell, not the new headless mode.** Full Chromium in
  its new headless mode (Playwright's `channel="chromium"`) drew WebGPU
  correctly, as read back from the GPU and from the canvas's
  `toDataURL()`, but composited a blank canvas: a page that clears a
  WebGPU canvas to red was screenshotted without the red, with every
  set of flags tried. The headless shell, and headed Chromium on Xvfb,
  showed it red. The scripts already use the headless shell.

With those, the flags that `scripts/browser.py` already had,
`--enable-unsafe-webgpu --enable-features=Vulkan,VulkanFromANGLE,DefaultANGLEVulkan
--use-angle=vulkan --ignore-gpu-blocklist`, put both renderers on the
L4, unchanged: WebGPU's adapter is `nvidia/lovelace`, and WebGL's
renderer `ANGLE (NVIDIA, Vulkan 1.4.357 (NVIDIA NVIDIA L4))`. A page
that only draws with WebGPU runs at 60 frames a second.

## What was run

`scripts/screenshots.py --no-build`, every scene, once with
`WIREOS_BROWSER_GPU=1` and once without, on the same build (`main` at
`b73a4f1`) and the same machine (8 vCPUs).

| | Time | Scenes drawn |
|---|---|---|
| L4 | 833 s | all 54 |
| SwiftShader | 3407 s, then stopped | 46 with WebGPU, 43 with WebGL 2 |

The SwiftShader run stopped when a WebGL 2 screenshot took longer than
`SCREENSHOT_TIMEOUT_MS` (180 s). So the GPU is at least four times as
fast here, and finishes where software did not.

The GPU's use stays low through the run: a frame of layers is little
work for it, and most of a scene's time is starting the server and the
app, loading, and the scene's own steps, in real time.

## The renderers compared on the GPU

On the L4, 16 of the 54 scenes had the renderers differ by more than
`RENDERER_TOLERANCE` (2). Comparing each with the same scene in the
SwiftShader run, which drew both renderers alike, they fall into three
causes.

**WebGL's mipmaps are made by the driver.** `home`, `hover`,
`phone-home`, `folder`, `gpu-crash`, `cards`, `unbuilt-terminal`,
`unbuilt-terminal-notice`, and `prompt-generating` differ only at
text that is scaled down or tilted: the labels of the small icons in a
folder's preview, the 3D cards. WebGPU on the L4 matches WebGPU in
SwiftShader there (by at most 5 to 9); WebGL on the L4 is the one that
moved. ViewWire's WebGPU renderer draws each level of a text texture's
mipmaps with the 2D canvas (`upload_text` in
`crates/viewwire-web/src/renderer/webgpu.rs`); its WebGL renderer
uploads the text and calls `generateMipmap` (`upload_text` in
`webgl.rs`), which OpenGL ES 3.0 leaves to the implementation: "No
particular filter algorithm is required." A page that compared
`generateMipmap`'s second level with a 2×2 box filter found:

| Texture | SwiftShader | L4 |
|---|---|---|
| 256×128 | box, within 1 | box, within 1 |
| 250×90 | off by up to 94 | box, within 1 |
| 251×91 | off by up to 136 | box, within 1 |

A text texture is rarely a power of two. Where a level has an odd side,
SwiftShader resamples, as the 2D canvas does too, and the two renderers
agree in software; the L4 takes a plain 2×2 box and drops the odd row.
That is why WebGL differed from WebGPU by up to 85 there, its small
text a little shifted.
Ruled out on the way: the texture sampler (the same in both renderers,
and sampling inside a branch or outside it gave the same pixels), and
the 2D canvas's GPU rasterization (`--disable-accelerated-2d-canvas`
changed nothing).

**Fixed.** ViewWire's WebGL renderer now draws its mipmaps with the 2D
canvas as WebGPU's does (ViewWire's `7d6165a`). Run again on the L4,
the nine scenes above and `calendar` and `orchestrator` all compare
equal, within 2; in SwiftShader, `home`, `cards`, and `folder` within 1.

**The screenshot races the app.** In one run, `calendar` on the L4 had
its Day, Week, Month, and Today buttons narrower with WebGPU than in the
other three screenshots; in the SwiftShader run, its WebGL 2 screenshot
showed the home screen's photo, Calendar not drawn yet. Run again, it
passed, with an extra second of real time after opening the app and
without. The
page's clock is `screenshots.py`'s own (`MANUAL_CLOCK`), but the server
and the apps keep real time: after a click the script waits
`ROUND_TRIP_S` (0.25 s) of real time, and a `Wait` moves only the
page's clock, in however little real time its frames take. Narrower
buttons are likely what Calendar lays out before the display's reports
of text sizes arrive. On a GPU the frames take almost no time, so less real time
passes before the shot; in software the machine is so loaded that an
app can be slow to start at all. Scenes that SwiftShader alone failed,
such as `prompt` and `key-missing`, with the whole picture different,
are the same race.

**Fixed: the shot waits for the scene to settle.** `screenshots.py`
now counts, in the page, the messages on the display's WebSockets and
the requests and pictures in flight, and after loading and after each
step runs frames, without the page's time passing, until the count has
not changed for a while of real time and a few frames (`settle`).
Measured before choosing the thresholds, opening Calendar on the L4 had
no pause over 0.13 s within the app's answer, and loading none over
0.73 s; with SwiftShader, a fixed 0.25 s after the click had let 26 of
the 84 messages of that answer through, and a frame of the opening took
over 10 s. Run again on the L4, 53 of the 54 scenes compare equal, in
14 min 22 s against 13 min 53 s before; `calendar-week` is within 2.
The one left, `phone-calendar-week`, differs by 6 at the rim of the red
dot of the current time, an edge at a fraction of a pixel, not a race.

With SwiftShader, `calendar`, `prompt`, `key-missing`, and `home` now
compare equal. `calendar-week` and `prompt-confirm` still differ, by
the apps' own clocks: libfaketime starts Calendar's clock at a fixed
time but lets it run, so the line of the current time moves on between
the two renderers' shots, minutes apart in software; and the seconds
the agent has been working, under the prompt field, change every
second, so that scene never settles in software and is shot when
`settle` gives up.

**A small, steady difference.** `calendar-week` differed by 3 at about
2,400 pixels, the same in two more runs: one over the tolerance, not a
race. With `settle`, it is within 2.

## What this means

- `WIREOS_BROWSER_GPU=1` works on a Linux server's NVIDIA GPU with the
  scripts as they are, given a kernel with DRM, and is several times as
  fast as SwiftShader. It suits `scripts/record.py`, whose clips are slow
  because software frames are, and the tests that only look at what is
  drawn.
- With WebGL's mipmaps drawn by the 2D canvas and the shots waiting for
  the scene to settle, its two renderers compare equal on the L4 in 53
  of the 54 scenes, in about a quarter of an hour: the way to run
  `scripts/screenshots.py` on a machine with a GPU. In software, a scene
  is now slower, since it waits for the app to finish drawing, and the
  apps' clocks still move between the two renderers' shots.

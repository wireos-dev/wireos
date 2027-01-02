"""The flags the scripts here launch Chromium with.

By default each script draws in software, with SwiftShader, so that its
pixels do not depend on the machine's GPU, and CI and every machine
draw the same. With `WIREOS_BROWSER_GPU=1` in the environment, Chromium
draws with the machine's GPU instead, through ANGLE on Vulkan for WebGL
and Dawn on Vulkan for WebGPU, which takes the drawing off the CPU on a
machine that has a GPU. It needs the headless shell, which the scripts
launch, and on Linux a kernel with DRM; its two renderers do not yet
draw alike, so screenshots that are compared stay in software. See
docs/experiments/gpu-in-headless-chromium.md.
"""

import os
import sys

# The environment variable that selects the GPU.
GPU_VARIABLE = "WIREOS_BROWSER_GPU"

# Hardware drawing in headless Chromium on Linux: Vulkan for both APIs,
# and the blocklist ignored, since a server's GPU is often on it.
GPU_FLAGS = [
    "--enable-unsafe-webgpu",
    "--enable-features=Vulkan,VulkanFromANGLE,DefaultANGLEVulkan",
    "--use-angle=vulkan",
    "--ignore-gpu-blocklist",
]


def uses_gpu() -> bool:
    """Whether the environment asks for the GPU."""
    value = os.environ.get(GPU_VARIABLE, "")
    if value not in ("", "0", "1"):
        raise SystemExit(f"{GPU_VARIABLE} is {value!r}: it must be 1, 0, or unset")
    return value == "1"


def chromium_flags(software: list[str]) -> list[str]:
    """The flags to launch Chromium with: `software`, the script's own
    flags for drawing in software, unless the environment asks for the
    GPU, which is said on standard error so that a run's output shows
    how it drew."""
    if not uses_gpu():
        return list(software)
    print(f"{GPU_VARIABLE}=1: Chromium draws with the machine's GPU", file=sys.stderr)
    return list(GPU_FLAGS)

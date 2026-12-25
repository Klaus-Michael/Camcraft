+++
title = "FAQ"
description = "Quick answers and where to find help."
weight = 7
+++

## CamCraft will not start on Windows, or my PC freezes. What should I try?

Start with [Windows troubleshooting](@/guide/reference/windows-troubleshooting.md).
It explains graphics backend options, checks for a freezing PC, and what to
include in a problem report. If CamCraft shows a refusal message, look it up
in [Troubleshooting](@/guide/reference/troubleshooting.md).

## My posted program looks wrong in an online G-code viewer

Compare the program against the toolpath view in CamCraft first. If the
toolpath view looks right, check your viewer settings before reporting a post
bug:

- **Lathe or diameter mode**: turn off lathe/diameter mode for milling programs
  (for example, **Diameter Mode (Lathe)** in NC Viewer halves X values and
  distorts arcs).
- **Units**: match the viewer units (`mm` or `inch`) to your post output.
- **Arc centre mode**: match `G90.1` (absolute) or `G91.1` (incremental) to
  what the post emits.

If the program still looks wrong after checking those settings, include the
post name, the project file, and the posted G-code in your bug report.

## Support CamCraft

Support CamCraft through [GitHub Sponsors](https://github.com/sponsors/NeoTech)
or make a [donation on Ko-fi](https://ko-fi.com/camcraft).

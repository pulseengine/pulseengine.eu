+++
title = "Errata"
description = "Known faults in released PulseEngine software, in one place: which versions, what goes wrong, what to do now, and the version that fixes it."
template = "page.html"

# One entry per fault, in step with the headings below. While `fixed_in` is missing,
# templates/product.html shows one line on the product's page. Set it, and the line goes away.
[[extra.errata]]
id = "WOHL-1"
product = "wohl"
affected = ["0.1.0", "0.7.0"]  # first and last affected release
short = "Do not rely on wohl to warn you of a water leak: it can miss one."
+++

Chip makers publish one errata sheet per chip, with every known fault, the affected versions and a way around it. This is
ours. A fault stays listed after it is fixed, with the version that fixes it.

This page is new. So far only wohl is entered. For all other projects, look at the README and the release notes.
What is listed for the tools of a varve layer is on the [layers](@/layers/_index.md) page.

| Number | Product | Affected | Fixed in |
|---|---|---|---|
| [WOHL-1](#wohl-1) | wohl | all versions, 0.1.0 to 0.7.0 | not fixed yet |

## WOHL-1: alarms can be missed, and nobody is called {#wohl-1}

**Do not rely on wohl to warn you of a water leak.**

- **Affected:** all versions so far (0.1.0 to 0.7.0) and builds from the source code.
- **What goes wrong:** wohl can miss a leak and raise no alarm. Other alarms can be missed too, for example freeze,
  overheating and air quality. Installed as a system service as our guide describes (versions 0.2.0 to 0.7.0), the hub can
  stop right after starting, over and over, and watch nothing. Even when wohl does raise an alarm, it only writes it
  to its log. It makes no sound and sends nothing to your phone.
- **What to do now:** use a separate water-leak alarm that makes its own noise, and separate alarms for anything else
  you count on.
- **Fixed in:** not fixed yet. We are working on an update.
- **Published:** 31 December 2026, in [wohl's README](https://github.com/pulseengine/wohl#readme) and on its release pages.

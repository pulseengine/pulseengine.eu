+++
title = "Optimize a module"
description = "loom optimizes a WebAssembly module and checks changed functions against the original before keeping them."
weight = 2
draft = false

[extra.exercise]
repo = "loom"
page = "how-to/optimize"
snippet = "optimize"
after = []
expect = "✅ Optimization complete!"
+++

loom takes a WebAssembly module and
rewrites it, keeping a changed function only when a solver-backed check shows it
equivalent within its model, or for a reason its trust ledger lists. A function
too large to check is reverted, not kept.

Run the command and compare the output. Everything in it comes from the
pinned page, not from this one.

+++
title = "Optimize a module"
description = "loom optimizes a WebAssembly module and keeps a change only when it can show the change is safe."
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
rewrites it, keeping a changed function only when it can show the change is
equivalent within its model, or for a reason its trust ledger lists.

Run the command and compare the output. Everything in it comes from the
pinned page, not from this one.

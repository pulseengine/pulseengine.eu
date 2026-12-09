+++
title = "Optimize the fused module"
description = "Step two of the chain: loom optimizes the module and keeps a change only when it can show the change is safe."
weight = 2
draft = true

[extra.exercise]
repo = "loom"
page = "how-to/optimize"
snippet = "optimize"
after = ["fuse"]
+++

The step before this one left a single module. loom takes a module and
rewrites it, keeping a changed function only when it can show the change is
equivalent within its model, or for a reason its trust ledger lists.

Run the command and compare the output. Everything in it comes from the
pinned page, not from this one.

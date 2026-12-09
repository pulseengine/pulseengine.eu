+++
title = "Fuse two components into one"
description = "Step one of the chain: meld fuses a consumer and a provider component into a single module."
weight = 1
draft = true

[extra.exercise]
repo = "meld"
page = "how-to/fuse-compact-reproducible"
snippet = "fuse-pack-rebase"
after = []
+++

A component rarely travels alone. A consumer imports an interface and a
provider exports it. meld fuses the two into one module.

This is the first step, so nothing comes before it. Run the command below and
compare what you see with the expected output.

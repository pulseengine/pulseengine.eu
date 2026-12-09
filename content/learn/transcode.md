+++
title = "Transcode toward native code"
description = "Step three of the chain: synth transcodes the optimized module toward native ARM or RISC-V code."
weight = 3
draft = true

[extra.exercise]
repo = "synth"
page = "how-to/lower-cortex-m-relocatable"
snippet = "lower-cortex-m-relocatable"
after = ["optimize"]
+++

The last step leaves WebAssembly behind. synth transcodes a module toward
native code for ARM or RISC-V, using program synthesis.

Run the command and compare the output with the expected one.

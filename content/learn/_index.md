+++
title = "Learn"
description = "Follow one component through the chain, one step at a time: fuse it, optimize it, transcode it. Every command and every output on these pages comes from a tested snippet in the tool's own repository."
draft = false
sort_by = "weight"
template = "learn.html"
page_template = "exercise.html"
+++

Each exercise is one step in the chain. The story says what the step does and
why; the command and its expected output are copied from the tool's own
documentation, at the release this site pins, and that repository's CI runs
them on every release.

The first exercise, loom's optimize step, is open now. meld's fuse and synth's
transcode steps join when those tools pin their docs at a release.

Where the browser has WebGL, a honeycomb over the list below draws the same path. Finish a step
with **I did it** and its hex turns silver; paste a line of your output on the
exercise page and, when it matches the expected line, the hex turns gold.
Progress stays in this browser.

## For agents

The path is also data: [/learn/learn.json](/learn/learn.json). Fetch it, do
the exercises in `after` order, run each `command`, and compare one line of
your output with `expect` by the exercise's `verify.rule`. Skip an exercise
whose `verify.status` is not `ready`: its command or expected line is not
pinned yet, so there is nothing to compare against.

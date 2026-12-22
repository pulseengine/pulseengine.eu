+++
title = "Kernel Coverage"
template = "docs.html"
description = "Which Zephyr kernel files gale replaces or helps, and what is verified in each"
weight = 3
+++

# Gale Kernel Coverage

Comprehensive accounting of every `.c` file in `zephyr/kernel/` and its Gale status.

Total kernel source files: 51 (excluding `dynamic_disabled.c`, which is the
`!CONFIG_DYNAMIC_THREAD` fallback for `dynamic.c`).

## Status Legend

| Status | Meaning |
|--------|---------|
| REPLACED | Gale C shim replaces upstream; CONFIG guard excludes original |
| HELPERS | Gale provides decision helpers, most with Verus-checked contracts; upstream .c still compiled. Some helpers are not called by the kernel yet; the table says which. |
| EXCLUDED | Assessed and intentionally excluded from Gale scope |

## File Coverage Table

| # | File | Lines | Status | Detail |
|---|------|------:|--------|--------|
| 1 | `sem.c` | 237 | REPLACED | `CONFIG_GALE_KERNEL_SEM` — verified semaphore state machine |
| 2 | `mutex.c` | 337 | REPLACED | `CONFIG_GALE_KERNEL_MUTEX` — verified ownership + lock_count |
| 3 | `msg_q.c` | 516 | REPLACED | `CONFIG_GALE_KERNEL_MSGQ` — verified ring buffer index arithmetic |
| 4 | `stack.c` | 222 | REPLACED | `CONFIG_GALE_KERNEL_STACK` — verified LIFO count/capacity |
| 5 | `pipe.c` | 358 | REPLACED | `CONFIG_GALE_KERNEL_PIPE` — verified reset and closed-pipe errors when writing; byte counts proven only on a model |
| 6 | `events.c` | 448 | REPLACED | `CONFIG_GALE_KERNEL_EVENT` — verified post/set/clear; wait-any/all condition checked with Kani |
| 7 | `poll.c` | 810 | REPLACED | `CONFIG_GALE_KERNEL_POLL` — verified signal-raise decision |
| 8 | `futex.c` | 105 | REPLACED | `CONFIG_GALE_KERNEL_FUTEX` — verified value comparison |
| 9 | `timeslicing.c` | 161 | REPLACED | `CONFIG_GALE_KERNEL_TIMESLICE` — verified yield decision when a slice expires |
| 10 | `kheap.c` | 218 | REPLACED | `CONFIG_GALE_KERNEL_KHEAP` — verified wait/return decision after an allocation attempt |
| 11 | `fatal.c` | 179 | REPLACED | `CONFIG_GALE_KERNEL_FATAL` — error classification proven in an inner function; the contract of the function the kernel calls covers only unknown codes |
| 12 | `mempool.c` | 204 | REPLACED | `CONFIG_GALE_KERNEL_MEMPOOL` — verified return/fail decision after an allocation attempt |
| 13 | `dynamic.c` | 175 | REPLACED | `CONFIG_GALE_KERNEL_DYNAMIC` — verified thread pool tracking |
| 14 | `smp.c` | 264 | HELPERS | `CONFIG_GALE_KERNEL_SMP_STATE` — verified CPU start/stop counter, not called by the kernel yet |
| 15 | `sched.c` | 1605 | REPLACED | `CONFIG_GALE_KERNEL_SCHED` — upstream scheduler C in gale's file; Rust preemption decision proven but not switched on |
| 16 | `thread.c` | 1367 | REPLACED | `CONFIG_GALE_KERNEL_THREAD_LIFECYCLE` — upstream thread C in gale's file; counting proven only in a separate Rust model |
| 17 | `mem_slab.c` | 353 | REPLACED | `CONFIG_GALE_KERNEL_MEM_SLAB` — verified block count tracking |
| 18 | `queue.c` | 498 | REPLACED | `CONFIG_GALE_KERNEL_QUEUE` — verified wake/insert and dequeue/empty decisions |
| 19 | `mailbox.c` | 461 | REPLACED | `CONFIG_GALE_KERNEL_MBOX` — verified data size (minimum) and match/wait decision |
| 20 | `condvar.c` | 171 | HELPERS | Verified signal/broadcast/wait decisions, called from gale's C file; Zephyr still compiles the upstream file as well |
| 21 | `work.c` | 1275 | HELPERS | 2 decision helpers, partly specified, not called by the kernel yet; upstream compiled |
| 22 | `timeout.c` | 351 | HELPERS | Tick arithmetic proven in Rust helpers, not called by the kernel yet; upstream compiled (defines z_abort_timeout) |
| 23 | `timer.c` | 434 | HELPERS | Status-increment helper verified, not called by the kernel yet; upstream compiled (defines sys_clock_announce) |
| 24 | `banner.c` | 48 | EXCLUDED | Prints startup text, no kernel state, no safety impact |
| 25 | `version.c` | 21 | EXCLUDED | Returns compile-time constant KERNELVERSION, no logic |
| 26 | `main_weak.c` | 30 | EXCLUDED | Weak default main() stub, linker fallback only |
| 27 | `errno.c` | 57 | EXCLUDED | Per-thread errno accessor, no kernel state mutation |
| 28 | `float.c` | 47 | EXCLUDED | FPU context save/restore, delegates to arch_float_*, no logic |
| 29 | `busy_wait.c` | 128 | EXCLUDED | Cycle-counting spin loop, hardware-dependent, no kernel state |
| 30 | `boot_args.c` | 94 | EXCLUDED | Bootargs string parser, pre-kernel init only, no safety impact |
| 31 | `compiler_stack_protect.c` | 65 | EXCLUDED | Stack canary handler + guard variable, compiler infrastructure |
| 32 | `irq_offload.c` | 23 | EXCLUDED | Semaphore-guarded arch_irq_offload wrapper, test infrastructure |
| 33 | `sys_clock_hw_cycles.c` | 52 | EXCLUDED | Hardware cycles-per-sec variable + weak update function, driver glue |
| 34 | `nothread.c` | 83 | EXCLUDED | Single-threaded fallback (k_sleep/k_is_in_isr), !MULTITHREADING only |
| 35 | `usage.c` | 484 | EXCLUDED | Thread runtime stats (cycle counting), monitoring/debug only |
| 36 | `obj_core.c` | 287 | EXCLUDED | Object core framework (linked list + stats), debug/introspection only |
| 37 | `thread_monitor.c` | 110 | EXCLUDED | Thread list iteration (k_thread_foreach), debug/monitoring only |
| 38 | `spinlock_validate.c` | 52 | REPLACED | `CONFIG_GALE_KERNEL_SPINLOCK_VALIDATE` — verified lock, unlock and owner checks; only on SMP builds, for spinlock validation |
| 39 | `device.c` | 277 | EXCLUDED | Device model init/lookup, no kernel primitive state |
| 40 | `init.c` | 652 | EXCLUDED | Kernel boot sequence orchestration, calls into all subsystems |
| 41 | `idle.c` | 104 | EXCLUDED | Idle thread loop, power management glue, no kernel state |
| 42 | `system_work_q.c` | 38 | EXCLUDED | Defines single system workqueue thread, trivial init |
| 43 | `priority_queues.c` | 30 | EXCLUDED | Red-black tree wrappers for CONFIG_SCHED_SCALABLE, data structure glue |
| 44 | `ipi.c` | 204 | HELPERS | IPI mask computed in Rust and called from gale's scheduler file on SMP builds; its result is not specified in Verus; upstream compiled |
| 45 | `atomic_c.c` | 414 | EXCLUDED | Software atomic operations fallback, compiler/arch intrinsics |
| 46 | `mmu.c` | 1837 | EXCLUDED | Memory management unit, arch-specific page table management |
| 47 | `mem_domain.c` | 424 | REPLACED | `CONFIG_GALE_KERNEL_MEM_DOMAIN` — verified size and overlap check for a pair of partitions; the loop over all partitions is not verified |
| 48 | `userspace.c` | 1039 | REPLACED | `CONFIG_GALE_KERNEL_USERSPACE` — verified access decision, and type and permission errors when an object is validated |
| 49 | `userspace_handler.c` | 89 | EXCLUDED | Userspace handler stubs, syscall verification helpers |
| 50 | `cpu_mask.c` | 72 | REPLACED | `CONFIG_GALE_KERNEL_CPU_MASK` — verified change of the CPU mask |
| 51 | `paging/statistics.c` | 251 | EXCLUDED | Demand paging statistics counters, monitoring only |

## Exclusion Rationale Summary

### Trivial / Boilerplate (files 24-34)

These files contain no safety-critical kernel state. They are startup
boilerplate, compiler infrastructure, hardware abstraction glue, or test
support. Replacing them would add zero safety value.

| File | Rationale |
|------|-----------|
| `banner.c` | Prints startup text, no kernel state, no safety impact |
| `version.c` | Returns compile-time constant, pure accessor |
| `main_weak.c` | Weak default main(), linker fallback only |
| `errno.c` | Per-thread errno accessor, standard C runtime glue |
| `float.c` | FPU enable/disable delegates entirely to arch layer |
| `busy_wait.c` | Hardware cycle-counting spin loop, no kernel state mutation |
| `boot_args.c` | Parses bootargs string at pre-kernel init, no runtime impact |
| `compiler_stack_protect.c` | Compiler-generated canary check, calls z_except_reason on fail |
| `irq_offload.c` | Test helper wrapping arch_irq_offload with a semaphore |
| `sys_clock_hw_cycles.c` | Stores hw cycles-per-sec, weak update for runtime frequency changes |
| `nothread.c` | Fallback k_sleep/k_is_in_isr for single-threaded (!MULTITHREADING) configs |

### Monitoring / Debug (files 35-37)

These files are compiled only under optional debug/monitoring Kconfig
options. They observe kernel state but do not participate in scheduling,
synchronization, or resource management decisions.

| File | Rationale |
|------|-----------|
| `usage.c` | Thread/CPU cycle accounting for runtime stats; read-only observation |
| `obj_core.c` | Object core registry (linked list + stats); introspection framework |
| `thread_monitor.c` | Thread list walk (k_thread_foreach); debug iteration only |

### Infrastructure / Platform (the excluded files from 39 on)

These files provide kernel infrastructure (boot, device model, memory
management) that operates below or outside the kernel primitive
layer that Gale targets.

| File | Rationale |
|------|-----------|
| `device.c` | Device model init, lookup, and power management |
| `init.c` | Kernel boot orchestration, calls all subsystem init |
| `idle.c` | Idle thread loop and power management hooks |
| `system_work_q.c` | System workqueue thread creation (3 lines of init code) |
| `priority_queues.c` | Red-black tree node wrappers for scalable run queues |
| `atomic_c.c` | Software fallback for atomic operations (compiler intrinsic replacement) |
| `mmu.c` | Page table management, virtual memory mapping |
| `userspace_handler.c` | Syscall verification handler stubs |
| `paging/statistics.c` | Demand paging hit/miss/eviction counters |

## Coverage Summary

| Category | Files | Lines |
|----------|------:|------:|
| REPLACED (CONFIG guard active) | 22 | 9,841 |
| HELPERS (decision helpers) | 6 | 2,699 |
| **Total files gale touches** | **28** | **12,540** |
| EXCLUDED (trivial/boilerplate) | 11 | 648 |
| EXCLUDED (monitoring/debug) | 3 | 881 |
| EXCLUDED (infrastructure/platform) | 9 | 3,692 |
| **Total excluded** | **23** | **5,221** |
| **Grand total** | **51** | **17,761** |

**gale touches 28 of 51 files (55%). In 21 of them gale's C code calls functions with Verus-checked contracts.** Line counts are the size of the upstream files when this table was made, not of verified code; they differ between Zephyr versions.

The 23 excluded files fall into three categories: boilerplate, debug and
monitoring, or platform infrastructure below the kernel primitive layer.
Optional shims for `usage.c`, `mmu.c` and `atomic_c.c` exist but are off by default.

The 28 files span the kernel's synchronization primitives
(semaphore, mutex, condvar, message queue, stack, pipe, event, poll, futex),
resource management (memory slab, kheap, mempool, queue, mailbox, work),
and scheduling/lifecycle (scheduler, thread, timer, timeout, timeslice,
fatal, dynamic, SMP state, CPU mask, IPI mask, spinlock validation), and userspace (memory domains, object
permissions).

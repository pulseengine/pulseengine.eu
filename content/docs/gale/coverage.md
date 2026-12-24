+++
title = "What gale covers"
template = "docs.html"
description = "The operating system parts gale provides today, and what became of the Zephyr coverage table"
weight = 3
+++

# What gale covers

gale provides operating system parts for microcontrollers. Today they cover:

| Area | Parts |
|------|-------|
| Scheduling and time | running and waking tasks, switching between programs on a fixed plan, thread states, priorities, wait queues |
| Memory protection and faults | checking ARMv7-M memory protection regions, working out the region values for a switch, safe values for outputs, what happens after a fault |
| Between tasks | semaphore, mutex, message queue, event flags |
| Drivers | GPIO, timer, UART, SPI, I2C, CAN, ADC, DAC, PWM, watchdog and DMA |

[Getting Started](/docs/gale/getting-started/) lists the modules one by one. [Verification Status](/docs/gale/verification/) says what is checked in them, and what is not.

## The earlier table on this page

Until December 2026 this page listed Zephyr's kernel source files and said which of them gale replaced. gale ended its Zephyr support on 24 December 2026, so the table no longer applies.

If you used gale with Zephyr, read the [security notice](/docs/gale/) first.

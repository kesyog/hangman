# Troubleshooting

Notes gathered while bringing hangman up on new hardware. Mostly nRF52 SWD/flashing
gotchas that cost real time to diagnose.

## SWD won't attach: "Target device did not respond to request"

If the board has been idle long enough to hit the advertising timeout, the firmware calls
`system_off()` (deep sleep). In System OFF the debug port is powered down, so `probe-rs`
(or any SWD tool) cannot attach — you'll see *"Target device did not respond to request"*
even though `VTref` reads a healthy ~3.3 V.

Get a fresh window by any of:

- **Wake the board** (press the wake/power button) and flash within the advertising window.
- **Power-cycle** the board (a real off→on) to cold-boot it — this is the most reliable and
  is unaffected by sleep state.
- Temporarily build with a long/no advertising timeout during bring-up so the board stays
  awake and reachable, then restore a sane timeout for production.

## `--connect-under-reset` times out after a full erase

`probe-rs erase --allow-erase-all` (or `nrfjprog --recover`) wipes **UICR**, which includes
`PSELRESET`. On the nRF52 the external reset is a *configurable* pin (via `UICR.PSELRESET`),
so once UICR is blank there is **no functioning hardware reset pin**. `--connect-under-reset`
then fails with:

```
Timeout while attaching to target under reset. ... Ensure the chip's reset pin is connected
```

even if you have wired nRESET correctly. Power-cycle to get a clean attach window instead. The
firmware writes `UICR.PSELRESET` back the first time that it boots, so `--connect-under-reset` works
again once the SoftDevice and firmware have been flashed and run.

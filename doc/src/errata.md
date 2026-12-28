# Board errata

Known hardware issues for each board revision. The KiCad files in `boards` are ahead of the
fabricated revisions, so check the `P0.0` and `P1.0` git tags to see each board as it was built.

## P1.0

### Load cell power switch (Q1) has the wrong pinout

Q1 was drawn using a PFET symbol whose pin numbers don't match the industry-standard numbering for
SOT-23 packages, so the pads don't line up with the specified SSM3J378R:

| Pad | Net on board      | SSM3J378R pin |
|-----|-------------------|---------------|
| 1   | E+ (drain)        | Gate          |
| 2   | `/VDDA_ON` (gate) | Source        |
| 3   | VCC (source)      | Drain         |

A board built as drawn can't switch the load cell excitation voltage (E+) correctly. Q1 needs to be
hand-wired such that each pin connects to the matching net.

Fixed in the KiCad files. The footprint locations haven't moved, so a P1.0 stencil can be reused.

### Load cell signal wire labels are swapped

The `Wht` and `Grn/Blu` silkscreen labels next to the load cell connector (J1) are switched. There's
no real functional effect since calibration takes care of the reversed polarity, but the two wires
can be swapped if desired.

Fixed in the KiCad files.

## P0.0

### HX711 analog supply is set too high

R1 (20k) and R2 (8.2k) set the HX711's analog supply (E+) to 4.3V, which is above the battery
voltage. The regulator always rails to its input, so the excitation voltage isn't isolated from load
transients. Use a 16-17k resistor for R2 instead to get 2.7-2.8V.

It's possible that this doesn't actually matter since the ADC makes ratiometric measurements.

Not fixed in the KiCad files, aside from a note in the schematic.

# Probe operation: where each post keeps the result

The Probe operation touches the part with a touch probe and measures it. In
**Bore** and **Boss** mode it measures the centre of the feature on X and Y,
and also the X and Y diameter error: the measured width minus the nominal
diameter, in the program's unit (mm or inch). A positive error means that
the feature is larger than nominal, a negative error that it is smaller.

The program keeps each value in a parameter of the control. The table names
the parameters for each post. On a bore or a boss the centre deviations are
the first two parameters (X, then Y), and the diameter errors are the next
two.

| Post | Centre deviation X, Y | Diameter error X, Y | Where you read the values |
|---|---|---|---|
| Tormach PathPilot | `#190`, `#191` | `#192`, `#193` | A `DEBUG` line for each value, without a stop |
| LinuxCNC | `#190`, `#191` | `#192`, `#193` | A `DEBUG` line for each value, without a stop |
| Fanuc | `#190`, `#191` | `#192`, `#193` | Measure only: the `#3006` stop names them |
| Haas | `#190`, `#191` | `#192`, `#193` | Measure only: the `#3006` stop names them |
| Doosan DNM | `#190`, `#191` | `#192`, `#193` | Measure only: the `#3006` stop names them |
| Mach4 | `#190`, `#191` | `#192`, `#193` | Measure only: the `#3006` stop names them |
| Mazak | `#190`, `#191` | `#192`, `#193` | Measure only: the stop comment before `M00` names them |
| Siemens 840D | `R90`, `R91` | `R92`, `R93` | Measure only: the `MSG` before `M0` names them |

- On the Haas post the first parameter is the post option
  `probeResultVar` (190 when it is not set). The diameter errors follow the
  deviations: with `probeResultVar` 500 they are `#502` and `#503`. A value
  that would land outside the common variables (`#100`-`#199`,
  `#500`-`#999`) or on a trip variable is refused when you post.
- The Fanuc-style controls (Fanuc, Haas, Doosan DNM, Mach4, Mazak) and the
  Siemens 840D show a message only with a stop. When the operation sets a
  work offset, the program does not stop for the values: read the
  parameters on the control's variable page.
- The diameter error is reported only. It has no tolerance test, and it does
  not change a work offset or a tool offset.
- A slot or a rectangle that is measured on one axis only has one deviation
  and one diameter error: on a Y slot they are `#190` and `#191`.

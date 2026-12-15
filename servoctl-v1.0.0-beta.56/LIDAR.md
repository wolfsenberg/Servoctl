# LiDAR: the simulation now, the real sensor later

servoctl 1.0.0-beta.56 has a simulated LiDAR. A 2D laser scanner sits at the arm's base and
watches a plane level with the table. While anyone or anything is inside the arm's reach, the
arm is held where it is, and it goes on by itself once the area is clear. This page describes
what the simulation does, and what changes when a real LiDAR is fitted to the arm.

> **Not a safety device.** Neither the simulation nor a hobby LiDAR such as the RPLIDAR C1 is a
> certified safety device. servoctl's hold is a software stop: the servos hold their position
> because the program tells them to. A cell that people walk into needs a safety-rated laser
> scanner (IEC 61496-3, type 3) wired through a safety relay that cuts the servos' power by
> itself. A risk assessment of the real cell decides what is needed. Treat this page as a
> starting point, not as that assessment.

## 1. What it does

Turn it on in the **LiDAR** tab ("Simulated LiDAR"). The setting is remembered.

- **The scan.** Ten scans a second, 500 points each (one every 0.72°), from 0.05 to 12 m.
  Readings scatter by 1 cm, about 1 beam in 100 comes back empty, and about 1 in 500 returns a
  stray point. These are the figures of a SLAMTEC RPLIDAR C1, the sensor this guide assumes.
- **The cell.** The walls, the booth (seen but never counted as an intruder), and whoever and
  whatever you add from the tab:
  - **Send a person in:** someone walks in from the edge of the cell, stands inside the stop
    field for 3 to 6 seconds, then leaves.
  - **Put something down:** a box between 6 and 30 cm across appears somewhere in the cell,
    inside or outside the fields, and stays until you clear the cell.
  - **People come and go by themselves:** every 5 to 12 seconds someone enters. About a third
    walk into the stop field; the rest walk past outside the warning field.
  - **The LiDAR fails:** no more scans arrive.
- **The verdict.** The guard sees only the points, exactly as it will with a real scanner, and
  is in one of four states:
  - *Clear:* nothing near.
  - *Someone near:* something is in the warning field. It is shown and nothing else happens.
  - *Arm held:* something is in the stop field. The arm stops where it is: the spray goes on
    hold and keys move nothing.
  - *No scans:* the scanner has gone quiet for 0.35 s. The arm is held, because a guard that
    cannot see is no guard.
- **Resuming.** The arm goes on by itself once the stop field has been clear for a full second,
  and a spray continues from where it stopped. Pressing Resume while something is still inside
  is refused. Pressing STOP while the LiDAR holds the arm makes it your stop: it stays stopped
  until you resume it, whatever the LiDAR sees.

## 2. The fields, and why they are that big

The fields follow ISO 13855, which sets how far from a hazard a protective device must detect
a person: **S = K × T + C**.

| | servoctl | where it comes from |
|---|---|---|
| Reach (the hazard) | 0.46 m | the shoulder offset plus every link of the SO-101 laid out straight, plus 2 cm for the jaw: as far as any part of the arm can get from its base, in any direction |
| K, approach speed | 1.6 m/s | ISO 13855's walking speed |
| T, response time | 0.32 s | two scans to confirm (0.2 s) + control loop and bus (0.02 s) + the arm coming to a stand (0.1 s) |
| K × T | 0.51 m | how far someone walking in travels before the arm has stopped |
| Measurement error | 0.03 m | the RPLIDAR C1's ±30 mm |
| **Stop field** | **1.00 m** | reach + K × T + error |
| Warning field | 1.30 m | stop field + 0.3 m |

Someone walking in is therefore detected, confirmed, and the arm stopped before they can reach
anything the arm can reach. The booth the arm paints into is a fixed part of the cell, so the
fields stop 5 cm short of its walls. The other numbers, all set in `src/lidar.rs`:

- **What counts as something:** at least 3 neighbouring points within 8 cm of each other, in 2
  scans running. A single stray return is never a person.
- **The arm's own base:** everything within 0.1 m of the base axis is ignored.

**What the simulation leaves out, and the real cell must not:** ISO 13855 adds a term **C** for
reaching over a horizontal scan plane. For a plane at height H above the floor,
C = 1200 − 0.4 H mm, and never less than 850 mm. A scan plane at table height sees a person's
body at the table's edge, but not a hand reaching in above the plane. The simulation shows the
principle; the real cell's fields come from its own risk assessment, which may mean a larger
field, a second plane, or a vertical light curtain at the table's open sides.

## 3. Fitting a real LiDAR

### Sensor

The software is written around a SLAMTEC **RPLIDAR C1**:

- 360° scanning at 8 to 12 Hz, 10 Hz typical; 5,000 samples a second; 0.72° resolution.
- 0.05 to 12 m on white targets, 6 m on black; ±30 mm accuracy.
- TTL UART at 460,800 baud, 8N1, through the USB adapter that comes with it.
- 5 V at about 230 mA, so it runs off its own USB lead rather than the servo supply.

Any 2D LiDAR that delivers 360° scans at 10 Hz or faster will work. For a cell people enter,
use a safety laser scanner; see the note at the top.

### Mounting

1. **Height.** Level with the table, about 3 cm above the arm's foot. That is below the hung
   object (its foot is 8 cm up) and below anything the arm does, so the arm never crosses the
   plane and its own links are never seen.
2. **Position.** As close to the base axis as possible. The arm's base will block part of the
   circle behind the scanner. Either mount the scanner under the table edge so that the blocked
   sector is a wall, or fit two scanners. A blocked sector that a person could walk through is a
   hole in the guard.
3. **Level.** Within 1°. At 1 m, every degree of tilt moves the plane 1.7 cm up or down.
4. **Direction.** Note which way the scanner's 0° points relative to straight ahead of the arm.
   That angle is its yaw offset (see below).

### Software

The guard (`lidar::Guard`) takes `lidar::Scan` values: 500 ranges in metres, NaN where nothing
came back, starting straight ahead of the arm and going anticlockwise seen from above, plus the
control loop's time. It does not care where the scans come from. Fitting the real sensor means
writing one source to replace `lidar::World::scan`:

1. Open the scanner's serial port at 460,800 baud. Send the RPLIDAR start-scan request and read
   the measurement packets (see SLAMTEC's protocol document for the C1).
2. Put every measurement into one of the 500 bins, `round(angle / 0.72°) mod 500`, keeping the
   nearest reading in each bin. Convert millimetres to metres. A bin with no reading, or a
   reading of 0, is NaN.
3. The RPLIDAR turns clockwise and servoctl counts anticlockwise:
   `servoctl angle = yaw offset − scanner angle`. Get the yaw offset by placing a box straight
   ahead of the arm and turning the offset until the radar draws it straight ahead.
4. Hand each finished scan to `Guard::take`, as `Controller::watch_lidar` does with the
   simulated one. Leave `Guard::watch` running every tick: an unplugged scanner then holds the
   arm within 0.35 s, with nothing extra to write.
5. Read the scanner on its own thread, not in the 100 Hz control loop. A serial read must never
   delay a servo tick.

### Fixed parts of the real cell

The simulation knows where the booth is from the spray settings. In a real cell, map every
fixed object in the scan plane (the booth, the conveyor's legs, a cabinet) and keep the fields
clear of them, as `Fields::in_booth` does with its 5 cm margin. The most robust way is to teach
the empty cell: record the ranges of a few scans with nobody there, and count a point only when
it is nearer than that recording by more than 5 cm.

## 4. Checking it on the real arm

These checks are what the tests in `src/lidar.rs` and `src/controller_tests.rs` do in
simulation:

- **Empty cell:** run it for ten minutes with nobody there. It should never hold the arm or warn.
- **Walking in:** walk in from every side at a normal pace. The arm should be stopped before
  you are within its reach plus 16 cm, the distance covered in its stopping time.
- **Walking past:** walk past outside the warning field. Nothing should happen.
- **Objects:** put objects of several sizes down inside and outside the stop field. Inside
  holds the arm until the object is taken away, plus one second; outside does not.
- **Unplugging:** pull the scanner's USB lead while the arm sprays. The arm should be held
  within 0.35 s, and go on one second after it is plugged back in.
- **Stopping time:** measure T on the real arm, from the scan that confirms someone to the last
  joint standing still, at the fastest speed it sprays at and with the supply it really has. If
  it is longer than 0.32 s, raise `ARM_STOP_S` and the fields will grow to match.

Sources: SLAMTEC RPLIDAR C1 specifications (slamtec.com, waveshare.com/wiki/RPLIDAR_C1). ISO
13855 as quoted in manufacturers' guides (Keyence's safety-distance guide; Leuze's calculation
wizards for area protection with a laser scanner).

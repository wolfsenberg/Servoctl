# LiDAR: the simulation now, the real sensor later

servoctl 1.0.0-beta.64 has a simulated LiDAR. A 2D laser scanner sits at the foot of the arm
and watches a plane just above the floor round it. While anyone or anything is inside the arm's
reach, the arm is held where it is, and it goes on by itself once the area is clear. This page
describes what the simulation does, and what changes when a real LiDAR is fitted to the arm.

> **Not a safety device.** Neither the simulation nor a hobby LiDAR such as the RPLIDAR C1 is a
> certified safety device. servoctl's hold is a software stop: the servos hold their position
> because the program tells them to. A cell that people walk into needs a safety-rated laser
> scanner (IEC 61496-3, type 3) wired through a safety relay that cuts the servos' power by
> itself. A risk assessment of the real cell decides what is needed. Treat this page as a
> starting point, not as that assessment.

## 1. What it does

Turn it on in the **LiDAR** tab ("Simulated LiDAR"). The setting is remembered.

- **The floor is a factory's, and the arm is a factory arm's size.** The LiDAR tab draws the
  arm the size of a FANUC paint robot (the P-250iB reaches 2.80 m): folded at rest it stands
  about 1.4 m (four and a half feet) off the floor on its base, at work about 2 m, taller than
  the people round it, and straight up about 3.7 m. Its platform, the spray booth and the
  conveyor are drawn at the same scale, 6.1 times an SO-101's. Everything else is its own
  real size: people are 1.7 m tall; the floor is 17.4 by 18 m with walls 6 m high; there is a
  strip-curtain doorway behind the arm and one on each side.
- **The shop is the team's model of it.** The hall, the booth and what stands about are laid
  out as in the team's Godot model of the cell (POWDER ARM, iteration H): dark sheet walls with
  green cladding high up and a dark concrete floor with yellow aisle lines; the grey concrete
  booth with a black handrail round its roof; steps up to the arm's platform; to the arm's left
  the blue cabinet with its black lid, the tool board, a drum, the orange box, the cart, the
  workbench, pallets of sheets, a sheet on trestles and a table, with wire shelving and pallet
  racking along the wall; to its right a drum, a hand truck and a pallet of boards; a row of
  navy columns with an orange rail down either side of the floor. The Spray tab draws the same
  shop round the same cell, without the LiDAR's zones, scan or people.
- **The scan.** Ten scans a second, 500 points each (one every 0.72°), from 0.05 to 12 m.
  Readings scatter by 1 cm, about 1 beam in 100 comes back empty, and about 1 in 500 returns a
  stray point. These are the figures of a SLAMTEC RPLIDAR C1, the sensor this guide assumes.
  The scanner looks out 8 cm over the arm's platform, 0.38 m over the floor: between the shin
  and the knee of anyone who walks up.
- **What it sees.** The walls, the booth, and everything that stands on the floor taller than
  the scan plane: the cabinet, the cart, the benches, the drums, the columns and the rest.
  Several of them stand inside the danger zone, as they do in the team's model. The scanner is
  taught the empty floor when it is switched on (section 3, *Fixed parts of the real cell*):
  a reading that is as far as the empty floor's, or further, is the cell itself and never an
  intruder. Whoever steps in front of a cabinet is nearer than it and is seen as ever. Behind a
  tall thing the scanner is blind, as a real one is; nobody is sent to stand there and nothing
  is put down there. Then there is whoever and whatever you add from the tab:
  - **Send a person in:** someone comes in by a door, walks up to the arm, stands inside the
    danger zone for 3 to 6 seconds watching it, then leaves by a door.
  - **Put something down:** a crate between 0.3 and 0.9 m across appears somewhere on the
    floor, inside or outside the zones, and stays until you clear the floor.
  - **People come and go by themselves:** every 5 to 12 seconds someone comes in. About a third
    walk up to the arm; the rest cross the floor from door to door outside the warning zone.
  - **The LiDAR fails:** no more scans arrive.
- **What you see.** In three dimensions: the danger zone in red and the warning zone in amber
  on the floor, the arm's reach as a dashed ring, the floor the scanner can see as a paler
  fan (whoever stands in it throws a shadow in it), a beam to every point in a zone, and every
  point of the scan (pale blue on the building and on what stands fixed, amber in the warning
  zone, red in the danger zone). The scanner is the yellow unit at the foot of the pedestal; its lamp is green, amber
  or red as it says. The expand button at the picture's top right opens it in its own window.
  **From above** is the same floor as a map on a metre grid, with the arm drawn from what its
  servos read.
- **The verdict.** The guard sees only the points, exactly as it will with a real scanner, and
  is in one of four states:
  - *Clear:* nothing near.
  - *Someone near:* something is in the warning zone. It is shown and nothing else happens.
  - *Arm held:* something is in the danger zone. The arm stops where it is: the spray goes on
    hold and keys move nothing.
  - *No scans:* the scanner has gone quiet for 0.35 s. The arm is held, because a guard that
    cannot see is no guard.
- **The danger zone's slider.** Under the picture, **Danger zone** sets how far from the arm's
  base the zone goes, from 1.0 to 8.0 m in steps of 0.1 m. The zone follows the slider as it is
  dragged and is remembered when it is let go; the warning zone is always 0.3 m further out.
  **Recommended** puts it back to the figure worked out in section 2 (3.34 m for this arm). A
  zone nearer than that is for trying things in the simulation only: the tab says so, in
  amber, because someone walking in could then reach the arm before it has stopped.
- **Resuming.** The arm goes on by itself once the danger zone has been clear for a full second.
  A spray continues from where it stopped, and a dance that was on hold goes on: the two are
  held and let go the same way. Pressing Resume while something is still inside
  is refused. Pressing STOP while the LiDAR holds the arm makes it your stop: it stays stopped
  until you resume it, whatever the LiDAR sees.

## 2. The zones, and why they are that big

The zones follow ISO 13855, which sets how far from a hazard a protective device must detect
a person: **S = K × T + C**.

| | on the factory floor | on the real SO-101 | where it comes from |
|---|---|---|---|
| Reach (the hazard) | 2.80 m | 0.46 m | as far as any part of the arm can get from its base, in any direction. The SO-101's is the shoulder offset plus every link laid out straight, plus 2 cm for the jaw; the factory floor's is a FANUC P-250iB's |
| K, approach speed | 1.6 m/s | 1.6 m/s | ISO 13855's walking speed |
| T, response time | 0.32 s | 0.32 s | two scans to confirm (0.2 s) + control loop and bus (0.02 s) + the arm coming to a stand (0.1 s) |
| K × T | 0.51 m | 0.51 m | how far someone walking in travels before the arm has stopped |
| Measurement error | 0.03 m | 0.03 m | the RPLIDAR C1's ±30 mm |
| **Danger zone** | **3.34 m** | **1.00 m** | reach + K × T + error |
| Warning zone | 3.64 m | 1.30 m | danger zone + 0.3 m |

These are the figures the tab calls **Recommended**. The slider can set the danger zone to any
distance from 1.0 to 8.0 m for the simulation (`Fields::with_protect`); the figures above are
what a real cell starts from.

The reach is the one figure that changes with the arm. The simulation uses the factory floor's;
a LiDAR fitted to the real SO-101 uses the SO-101's (`spray::reach_most()`). T is an assumption
either way: a 500 kg arm takes longer to stop than a desk arm, and the real figure has to be
measured on the real arm (section 4).

Someone walking in is therefore detected, confirmed, and the arm stopped before they can reach
anything the arm can reach. The booth the arm paints into is a fixed part of the cell, so the
fields stop 5 cm short of its walls. The other numbers, all set in `src/lidar.rs`:

- **What counts as something:** at least 3 neighbouring points within 8 cm of each other, in 2
  scans running. A single stray return is never a person.
- **The arm's own base:** everything within the pedestal's own radius of the base axis is
  ignored (0.44 m on the factory floor, 0.1 m on the SO-101).

**What the simulation leaves out, and the real cell must not:** ISO 13855 adds a term **C** for
reaching over a horizontal scan plane. For a plane at height H above the floor,
C = 1200 − 0.4 H mm, and never less than 850 mm. A scan plane near the floor sees the legs of
everyone who walks up, but not an arm reaching in above the plane. The simulation shows the
principle; the real cell's zones come from its own risk assessment, which may mean a larger
zone, a second plane, or a vertical light curtain at the cell's open sides.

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

The simulation knows where the booth is from the spray settings, and it is taught the rest:
when the LiDAR is switched on, the guard is given the ranges of the empty floor, beam by beam
(`Site::still`, `Guard::learn`), and counts a point only when it is more than 5 cm nearer than
that. That is why a cabinet, a column or a wall inside the danger zone holds nothing up.

In a real cell, do the same with real scans: with nobody there, record a few scans, keep the
nearest range of each beam, and hand that to `Guard::learn`. Teach it again whenever anything
fixed is moved. Two things to check on the real cell:

- **Blind spots.** Behind anything taller than the scan plane the scanner sees nothing. A
  person can stand there unseen. Either keep the danger zone clear of tall things, move the
  scanner, or fit a second one.
- **The margin.** 5 cm suits the RPLIDAR C1's scatter. Someone pressed flat against a cabinet,
  within 5 cm of it, is taken for the cabinet.

## 4. Checking it on the real arm

These checks are what the tests in `src/lidar.rs` and `src/controller_tests.rs` do in
simulation:

- **Empty cell:** teach it the empty floor, then run it for ten minutes with nobody there. It
  should never hold the arm or warn.
- **Walking in:** walk in from every side at a normal pace. The arm should be stopped before
  you are within its reach plus 16 cm, the distance covered in its stopping time.
- **Walking past:** walk past outside the warning zone. Nothing should happen.
- **Objects:** put objects of several sizes down inside and outside the danger zone. Inside
  holds the arm until the object is taken away, plus one second; outside does not.
- **Unplugging:** pull the scanner's USB lead while the arm sprays. The arm should be held
  within 0.35 s, and go on one second after it is plugged back in.
- **Stopping time:** measure T on the real arm, from the scan that confirms someone to the last
  joint standing still, at the fastest speed it sprays at and with the supply it really has. If
  it is longer than 0.32 s, raise `ARM_STOP_S` and the fields will grow to match.

Sources: SLAMTEC RPLIDAR C1 specifications (slamtec.com, waveshare.com/wiki/RPLIDAR_C1). ISO
13855 as quoted in manufacturers' guides (Keyence's safety-distance guide; Leuze's calculation
wizards for area protection with a laser scanner).

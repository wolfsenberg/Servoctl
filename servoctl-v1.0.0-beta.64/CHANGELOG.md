# servoctl — what changed, version by version

From 0.2.0 on, every release has its own number, its own zip, and a tag in the source's git history.
The number is shown at the bottom right of the window.

## 1.0.0-beta.64 — 2026-12-15 — It starts on every Windows 10 and 11, and on Linux from 2016 on

Reported: on a Windows 10 PC the program did not start, and Windows "said something about
version". Nothing in the arm, the spray, the dance, the LiDAR or the pictures is changed.

Tried under Wine (32-bit and 64-bit) and against the libraries of Ubuntu 16.04 and 18.04, not
on a real Windows PC. 176 tests pass.

**Windows: one program that runs on every Windows.** Until now the zip had one Windows
program, and it was 64-bit. On a 32-bit Windows 10, which many older office PCs have, Windows
refuses it with "This app can't run on your PC. To find a version for your PC, check with the
software publisher". Now:

- `servoctl.exe` is a 32-bit program. It runs on 32-bit, 64-bit and ARM Windows alike.
- `servoctl-64bit.exe` is the 64-bit program. On a 64-bit Windows 10 or 11, `servoctl.exe`
  starts it and steps aside, so those PCs run the same kind of program as before.
- Always start `servoctl.exe`. If only that file is copied to another PC, it still runs.
- It is built to start on Windows 7 (with its updates) and 8.1 too. That was checked by its
  list of Windows functions only; nobody has run it there.

**Windows: a PC without OpenGL 2 gets a window all the same.** The window is drawn with
OpenGL, which comes with the graphics driver. Windows' basic display driver, old graphics
chips and Remote Desktop give OpenGL 1.1, and the program then only showed a message. Now it
starts itself again drawing with Direct3D 12, which every Windows 10 and 11 has: with the
graphics card if its driver can, and otherwise in software. The Log says so once, and Setup,
Connection says what the window is drawn with. `servoctl.exe --direct3d` asks for it
outright. OpenGL stays the first choice everywhere it works.

Under Wine this was tried end to end with OpenGL forced down to 1.4: the program restarted
itself and drew its window in software. Wine cannot compile Direct3D 12's shaders, so that
last step was drawn through Vulkan there; on a real Windows it has not been run.

**Linux: from 2016 on, not from 2018.** The guides said "from about 2014". In fact the program
did not start on Ubuntu 16.04 or Debian 8: the library that talks to the X11 desktop asked
for functions that came into the system's `libxcb` in 2016. That library is now kept in
`vendor/` with one change, so that an older `libxcb` will do. Tried with the C library, the X11
libraries and the Mesa of Ubuntu 16.04 and of 18.04, and on 24.04. Ubuntu 14.04 and Debian 8
still do not start it (their `libxkbcommon` is too old), and the guides now say 2016.

**A new arm's first minutes had "Problem" in the status bar.** While a new arm calibrated
itself, the window's own housekeeping was refused like a key press, and the status bar said
"Problem: the arm is calibrating itself". It is taken silently now.

**Also.** A program that cannot open its window no longer talks to the servos first: the arm is
looked for once the window is up. On Linux, a window that cannot be opened says why in the
terminal.

**Size.** The Windows programs are 12.7 MB each where the one was 8.5 MB: Direct3D is the 4 MB.
It is not loaded unless it is used. The Linux program is the size it was (11.2 MB).

## 1.0.0-beta.63 — 2026-12-15 — The shop as the team's model has it; a slider for the danger zone

Tried on the simulated arm and in the window, on Linux and on the Windows build under Wine. Not
yet run on the real arm. 176 tests pass. The arm's drawing, the spray, the dance and the
LiDAR's rules are not changed.

**A slider sets the danger zone.** In the LiDAR tab and in the LiDAR's own window, **Danger
zone** sets how far from the arm's base the zone goes: 1.0 to 8.0 m in steps of 0.1 m. The
zone on the floor follows the slider while it is dragged, the warning zone stays 0.3 m further
out, and the setting is remembered when the slider is let go. **Recommended** puts it back to
the distance the standard works out for the arm (3.34 m). Set nearer than that, the tab says in
amber that it is for the simulation only. Someone can be sent in at any setting; with a zone
too small to stand in, they stand as near it as they can get.

**The surroundings follow the team's Godot model (POWDER ARM, iteration H).** Both pictures now
draw the same shop round the cell:

- The hall: dark corrugated walls on a concrete plinth, green cladding high up on the wall
  ahead of the arm and on the one to its right, daylight through a row of windows there, a
  dark concrete floor with yellow aisle lines.
- The booth: grey concrete instead of white, a black handrail round its roof, slatted filter
  panels let into both its sides, a dark frame round its door. Its roof now stays on from
  every view but the ones from above.
- The platform: dark, with steps up to it behind the arm and a yellow block either side of
  their foot.
- To the arm's left: the blue cabinet with the round black lid, the wooden tool board with
  blue handles, a black drum with an orange lid, the orange box, the steel cart with grey
  blocks and a blue bin, the workbench on a blue frame, two pallets of grey sheets, a sheet on
  trestles, a table, wire shelving, and pallet racking (blue uprights, red beams) along the
  wall.
- To its right: a drum, a red hand truck with cartons, a pallet of boards, a bench by the wall.
- A row of navy columns with an orange rail down either side of the floor; grey parts and a
  frame hang from the one on the right. The conveyor's frames are navy.
- People are drawn as the model's worker: white hard hat, yellow vest, navy overalls.

The Spray tab gets the same shop, and none of the LiDAR's zones, scan or people.

**Things can stand in the danger zone.** In the model the cabinet, the cart and the rest stand
right beside the platform, inside the zone. The scanner is now taught the empty floor when it
is switched on: a reading as far as the empty floor's, or further, is the cell itself and holds
nothing up; anything nearer does, as before. That also covers the walls when the slider takes
the zone out to them. Behind a tall thing the scanner cannot see, as a real one cannot: nobody
is sent to stand there and nothing is put down there. [LIDAR.md](LIDAR.md) says how to teach a
real scanner the same way, and what to check.

**Signs read from any angle.** Seen at a slant, the DANGER sign lost its last line and its
respirator, and from the side both signs' words ran off their plates. The words are now fitted
to the plate, or left out when it is a sliver.

**Cost.** A frame of the Spray picture is 2,865 shapes where it was 2,032, and takes 1.25 ms
to lay out on the test computer where it took 0.86 ms.

Not changed, and still open: the scan's points are drawn over the picture, so they show
through things that stand nearer; the shoulder's stick-slip on slow moves; the supply's dips
(hardware).

## 1.0.0-beta.62 — 2026-12-15 — The factory and the booth as they were; a dance is held and let go like a spray; a truer LiDAR picture

Tried on the simulated arm and in the window. Not yet run on the real arm. 173 tests pass.

**The pictures are as they were in beta.60.** beta.61 made the object 20 cm wide as it comes.
The booth is built round the object, and round that one it outgrew the hall and the factory
floor: both pictures were spoilt. The object as it comes is 12 by 21 cm again, the width goes
up to 16 cm again, and a setting saved by beta.61 with the 20 by 19 cm object is put back to
12 by 21. The shorter waits beta.61 brought stay (a quarter turn 1.5 s, the conveyor 4 s).

**Dancing and spraying are held the same way.** While anyone or anything is in the danger zone
the arm is held where it is. A dance is now put on hold as a spray is: the Dance switch stays
on and says "on hold", and a second after the danger zone is clear the dance goes on by itself.
Before, the LiDAR ended a dance and it had to be switched on again. Switched off while on
hold, the dance is over; STOP pressed while on hold ends it, as STOP always does.

**A truer LiDAR picture.**

- The danger zone and the warning zone are drawn as far as the booth's front and no further,
  as the guard counts them: the booth is seen, and is no one.
- The floor the scanner sees is lit on the floor itself, under everything that stands on it,
  so a person, a crate or the booth throws a real shadow in it. (It was laid over the whole
  picture, booth and people included.)
- People and crates darken the floor where they stand, and so do the cabinet, the pallet and
  the rack: nothing floats.
- From above, the arm's platform and the conveyor's line are drawn in outline.

**One name for it.** The window, the log and the guides say **danger zone** and **warning
zone** everywhere (they said stop field, protective field and warning field by turns).

## 1.0.0-beta.61 — 2026-12-15 — Wider strokes, less standing still, a controlled LiDAR stop, people who walk smoothly

Tried on the simulated arm and in the window, and measured against the recordings the real arm
made on 15 December (beta.59 and beta.60). Not yet run on the real arm. 172 tests pass.

**What the real arm's recordings showed.** Five minutes of spraying were recorded tick by tick
(one object every 46 s):

| Of every 46 s | |
|---|---|
| Standing still while the object "turns" (3 s, four times) and the conveyor "moves" (10 s) | 22 s |
| Moving between faces and to rest | 15 s |
| Painting | 9 s |

The strokes across were 10 cm long and the base swung through 21° of its 159°. The control loop
never ran late (30,000 ticks of 10 ms, the longest 12 ms). The supply fell from 5.1 V to 4.0 V on the
moves to the left side, the back and the right side, where the elbow, the shoulder and the
wrist's roll all push at once; once, on beta.60, all six motors restarted there. And in the
two and a half minutes beta.60 was run on the arm, the simulated LiDAR held the real arm seven
times for simulated people.

**Wider strokes.** The object as it comes is now 20 cm wide and 19 tall (it was 12 by 21): the
widest sweep at which the arm still paints nearly its full height. In simulation the strokes
across are 17 cm, the base swings through 31° and the tool covers 20 cm from side to side. The
width can be set up to 24 cm (it was 16); the arm then reaches 15 cm of height and says so.

**Less standing still.** A quarter turn of the object comes as 1.5 s (it was 3) and the
conveyor's move as 4 s (it was 10). With no turntable and no conveyor on the bus those were
seconds the arm only waited. In simulation, at the Medium pace, an object now takes 38 s, 10 of them standing still.
Both are still set on the Spray tab, from 1 to 20 s and 2 to 60 s.

*Settings saved by an earlier version take these only where they were left as they came:* an
object of exactly 12 by 21 by 1.2 cm, a turn of exactly 3 s, a conveyor of exactly 10 s.
Anything set by hand is kept. What the arm had learnt for the old object starts again for the
new one.

**A controlled stop for the LiDAR.** When the LiDAR holds the arm, each joint is now held where
it will have come to a stand: a twentieth of a second of its speed further along its way, and
no further than it was being sent. Before, it was held at where it was last read, which a joint
on the move runs past and is pulled back to. STOP (Space) is as it was.

**People walk smoothly.** The LiDAR's picture is now given out fifty times a second while anyone
is walking (it was ten, with the scan), and the window redraws at its moving rate while they
walk, where it used to redraw two to ten times a second with the arm at rest. The scan's points
still change ten times a second, as a real scanner's do.

**Not changed, and why.** On every move between faces the shoulder has only 11° to go in two
seconds, creeps at 6°/s, and sticks and slips (it goes a degree at a jump, five times a second,
and the supply swings with it). Giving such a joint a brisker move of its own in the middle of
the move was tried: in simulation it made the moves jolt more and the strokes slower, so it is
not in this release. It needs trying on the real arm. The dips to 4.0 V are the power supply's:
the program already slows for them, and a stronger 5 V supply or a shorter, thicker lead is
what ends them.

## 1.0.0-beta.60 — 2026-12-15 — Back to beta.56; the LiDAR on a factory floor, the arm the size of a FANUC arm

Tried on the simulated arm and in the window. There is still no real LiDAR. 171 tests pass.

**Back to beta.56.** The program is beta.56 again: its LiDAR, its controls, its Spray tab. What
beta.57, beta.58 and beta.59 added is taken out: the choice of danger zone, learning the empty
room, the scanner-covered hold, the people with boxes and "walk in yourself", the room with the
table. Those versions stay in the history under their tags. On beta.56, this release changes
only what the LiDAR looks like, and the size of what it looks at.

**The arm is a factory arm's size.** The LiDAR's picture draws the arm the size of a FANUC
paint robot (the P-250iB reaches 2.80 m). Folded at rest it stands about 1.4 m (four and a half
feet) off the floor on its base; at work about 2 m, taller than the people round it; straight
up about 3.7 m. Its platform, the spray booth and the conveyor are drawn at the same
scale. It stands on the floor on its platform: no table.

**A factory floor at its real size, in three dimensions.** The LiDAR tab now has a picture like
the Spray tab's, of its own floor:

- a floor 17.4 by 18 m, walls 6 m high with a band of windows, steel columns, and a
  strip-curtain doorway behind the arm and one on each side;
- the arm's controller cabinet, a pallet of cartons and a rack of drums by the walls;
- people 1.7 m tall in hard hats and bright vests, who come in by a door, walk up with their
  legs and arms swinging, turn to watch the arm, and leave by a door; passers-by cross from door
  to door outside the fields;
- crates on pallets where something is put down;
- the stop field in red and the warning field in amber on the floor, the arm's reach as a
  dashed ring, each named with its size, and a ring round the feet of anyone in a field;
- the floor the scanner can see as a paler fan, so that whoever stands in it throws a shadow;
  a beam to every point in a field; every point of the scan;
- the scanner, a yellow unit at the foot of the pedestal, its lamp green, amber or red;
- in the corner, what the LiDAR says.

Drag to turn it, wheel to zoom, and the button at the top right opens it in its own window, with
the buttons to send a person in and put something down under it.

**From above** is the beta.56 map, clearer: on a metre grid with a 1 m bar, the doors, the
booth, the cabinet, the pallet and the rack, people as shoulders and a head with the way they
face, and the arm drawn from what its servos read.

**The fields are that arm's.** Reach 2.80 m; stop field 3.34 m (reach + 1.6 m/s × 0.32 s +
30 mm); warning field 3.64 m. On a real SO-101 the same rule gives 1.00 m and 1.30 m, as in
beta.56. The scanner looks out 8 cm over the arm's platform, 0.38 m over the floor.

**The Spray tab is as it was.** Nothing of the LiDAR is drawn in it.

**In the simulation,** people now come and go by the doors instead of appearing at the edge of
the cell, and the floor, its doors and what stands on it are given to the simulation rather than
built into it (`lidar::Site`), so the same guard runs a factory floor or an SO-101 on a table.

## 1.0.0-beta.59 — 2026-12-15 — The LiDAR's room round a 4.5 ft arm: a whole work area, not a miniature

Tried on the simulated arm and in the window. There is still no real LiDAR. 177 tests pass.

**The arm is 4.5 ft tall.** The LiDAR's room is now drawn round a production cell's arm,
1.37 m (4.5 ft) tall stretched straight up, standing on its work table, not round a desk-sized
SO-101. The arm, its platform, the booth and the conveyor are drawn 2.6 times the Spray tab's
size; people (1.7 m), the table's height (0.75 m) and the room are their own real size. The
table grows to about 3.9 by 5.6 m to carry the booth and the whole conveyor, and the room to
9.8 by 9.2 m and 3.6 m high, with room to walk round the table. Folded at rest the arm comes up
to a person's chest; stretched up it stands well over their head from the table top.

**The zones are a 4.5 ft arm's.** Its reach is 1.20 m (the SO-101's 0.46 m, scaled), so:

| Danger zone | beta.58 | beta.59 |
|---|---|---|
| Its reach alone | 0.49 m | 1.23 m |
| Its reach + stopping distance (recommended) | 1.00 m | 1.74 m |
| Wider | 1.30 m | 2.04 m |

The stopping distance itself (1.6 m/s × 0.32 s = 0.51 m) and the scanner's error (30 mm) do not
change with the arm's size.

**The scanner sits just under the arm's foot.** The plane is 4 cm over the arm's platform:
17 cm over the table top and 92 cm over the floor, still hip height for anyone at the table.
The arm's base, which the scanner sits in, is now the pedestal's own size (0.19 m round the
axis), and a reaching hand stops 2 cm outside it. Boxes are 24 to 45 cm tall, so that they
stand through the plane.

**The Spray tab is unchanged.** It draws the cell as it always has. Only the LiDAR tab's room
and its map are at the new size.

**A test made exact.** The controller's LiDAR test asked that every joint be quite still 0.15 s
after the hold. With the bigger zone the hold comes at another point of the stroke, where the
hold's own trim nudges a joint by a count or two a moment after it has stopped. The test now
asks what matters: every joint at a stand within the arm's stopping time, and none moving more
than 4 counts (0.35°) while it is held.

## 1.0.0-beta.58 — 2026-12-15 — The LiDAR's room at its real size; people who do things; the Spray tab left alone

Tried on the simulated arm and in the window. There is still no real LiDAR. 176 tests pass.

**Real sizes.** In beta.57 the LiDAR's people walked in the spray picture's hall, which is a
model drawn small, so the arm came out nearly as tall as a person. The LiDAR now has its own
room at its real size: about 4.9 by 4.8 m and 2.6 m high, three doors (behind the arm and on
each side), a tall cabinet in a corner, and in the middle a 0.75 m work table carrying the arm,
the booth and the conveyor. People are 1.7 m tall, so the SO-101 (0.46 m reach) comes up to a
standing person's belt. The scan plane stays 3 cm above the arm's foot, which is now 12 cm over
the table top and 87 cm over the floor: hip height for anyone at the table, and over the table it
catches arms reaching in and boxes set down.

**The LiDAR stays in the LiDAR tab.** The Spray tab's picture and its window are as they were
before the LiDAR: no beams, no zones, no people. The LiDAR tab has its own picture of the room
(with its own window, from the expand button). Over that picture, the spray's labels give way to
what is in the room ("You reach in · 1 other person · 1 box").

**People do things.** They come in by a door, go round the table (never through it, never
through the cabinet), do one job and leave:

- *Someone comes to look:* stands at the table behind the arm, watches, reaches in to the arm's
  base, steps back and goes.
- *Someone brings a box:* carries it in, sets it down near the arm, and goes. The box stays and
  keeps the arm held.
- *Someone takes the box:* walks to it, picks it up, carries it out.
- *Someone walks past:* crosses on the far side of the table, stops to watch from outside the
  danger zone, and goes.
- *A box left on the table.* And *People come and go by themselves* picks one of these every
  5 to 12 seconds.

They walk with their legs swinging, carry boxes in both hands, turn to face what they look at,
and reach with an arm that the scan sees.

**You can walk in.** *Walk in yourself* or *Walk in with a box* puts you in the room (orange
shirt, "You" over your head). Then *Go to the arm*, *Reach in*, *Set the box down* / *Pick up a
box*, *Step back*, *Leave*, or click the map from above to walk there.

**A person standing still stays a person.** At the scan's height, anything off the table is
someone standing there, and anything that has just moved is taken for a person; something lying
still on the table is a thing. Before, someone who stood still for a while became "something
big", and a box set down could be taken for a person for good. The hold itself never depended on
this.

**A hand on the scanner holds the arm.** Someone reaching in to the arm's base hid themselves
behind their own arm: the scanner saw only the hand, too near to measure, and let the arm go.
Now 14 or more beams side by side (10°) that bring nothing back where the room did mean
*Scanner covered*, and the arm is held until a second after it is uncovered. Anything new nearer
than the arm's base is counted too, no longer ignored. A reaching hand stops at the outside of
the base, as a real one does.

**Smaller fixes.** A box sitting still no longer flickers into a "walker" when its points split
between two neighbouring clusters (where it was is now compared over three scans at each end).
The beams are drawn thinner and start outside the arm's base, so they no longer hide the arm.
"Learn the cell" is now "Learn the room".

## 1.0.0-beta.57 — 2026-12-15 — The LiDAR in the 3D picture; a danger zone you choose; it learns the cell

Tried on the simulated arm and in the window. There is still no real LiDAR. 172 tests pass.

**The LiDAR is in the same picture as the spray.** The LiDAR tab now shows the Spray tab's 3D
picture, with the LiDAR in it:

- the scanner, a band round the arm's pedestal with a light in the colour of its verdict;
- its beams fanning out across the floor, and every point where it lands (pale blue on the cell
  itself, amber near the danger zone, red in it);
- the danger zone in red and the warning zone in amber on the floor, and the arm's reach as a
  dashed ring;
- hazard tape across the two new doorways;
- people walking in hard hats, with a red ring under anyone in the danger zone;
- boxes set down on the floor;
- in the picture's corner, what the LiDAR says ("arm held: a person 0.65 m from it").

The Spray tab's picture shows all of this too while the LiDAR is on, and so does its own window.
**From above** is the same cell as a map. It is now accurate: the hall's walls with their doors,
what stands in it, and the arm drawn from what its servos read rather than as a dot.

**The scan is of the cell the picture draws.** The LiDAR scans the hall's walls, its two
doorways (one behind the arm, one to its right, cut into the walls of the picture), the booth's
footing, the conveyor's posts, and the legs of the cabinet, the cart, the benches and the rack,
at the same places, worked out from the same figures the picture draws them by. The scan plane
is 12 cm above the floor, at shin height. A person is two legs walking, so two leg-sized things
side by side are reported as a person, and stay a person while the arm is held for them even
when one leg hides the other. Anything lower than the plane is not seen at all.

**It learns the cell first.** For its first second the arm waits while the guard learns the
empty cell, beam by beam. After that, only what comes at least 6 cm in front of the cell counts.
Nothing has to be mapped by hand, and a real scanner will be set up the same way. **Learn the
cell again** redoes it.

**You choose the danger zone:**

- its reach alone (0.49 m);
- its reach plus what someone walking in covers before it has stopped (1.00 m, ISO 13855,
  recommended, as it comes);
- or wider (1.30 m).

"Danger zone" is now the word everywhere: the banner, the log, the tab.

## 1.0.0-beta.56 — 2026-12-15 — A LiDAR at the arm's base: anyone in its reach, and the arm is held

Tried on the simulated arm, in the window on the simulated arm, and under Wine. There is no
real LiDAR yet: the scanner is simulated. 170 tests pass.

**What it is.** A 2D laser scanner at the arm's base, watching a plane level with the table, as
a SLAMTEC RPLIDAR C1 would: ten scans a second, 500 points each, ±30 mm, with the noise, gaps
and stray returns a real one has. A new **LiDAR** tab shows the cell from above as the scanner
sees it. The arm is in the middle, with three rings round it:

- its **reach**, 0.46 m;
- the **stop** field, 1.00 m: the reach, plus how far someone walking in at 1.6 m/s gets in the
  0.32 s it takes to see them in two scans and stop the arm (ISO 13855's S = K × T + C), plus
  the scanner's own error;
- the **warning** field, 1.30 m.

Every point of every scan is drawn, red inside the stop field and amber inside the warning
field. The people and objects actually in the cell are drawn faint underneath, since it is a
simulation.

**What it does.** Anything inside the stop field (three points side by side, in two scans
running) and the arm is held where it is. Keys move nothing, and a spray goes on hold with its
gripper shut. The banner says **Held by the LiDAR**, the toolbar **LiDAR · Arm held**. A second
after the field is clear the arm goes on by itself, and a spray carries on from where it
stopped. Resume is refused while something is inside. STOP pressed while the LiDAR holds the
arm is your stop: the LiDAR does not lift it. A scanner that stops sending scans holds the arm
within 0.35 s. The booth is a fixed part of the cell and has no field.

**What you can do in the cell:** send a person in (they walk in, stand inside the stop field a
few seconds, and leave); put something down (a box of some size, anywhere); clear the cell; let
people come and go by themselves (most walk past outside the fields and hold nothing up); make
the LiDAR fail.

**Tested:**

- Ten minutes of an empty cell never holds or warns.
- 59 people walking in from every side are all stopped for before they are within the reach
  plus the arm's stopping distance, and the arm is let go after they leave.
- 39 people walking past hold nothing.
- 79 objects: those inside hold the arm until they are taken away plus a second, those outside
  do not.
- One stray return is not a person.
- A silent scanner holds the arm.
- Five minutes of people coming and going.
- In the controller: the spraying arm stands still within its stopping time, keys move nothing,
  and the spray finishes the object after the hold.

**[LIDAR.md](LIDAR.md)** is the guide to fitting a real one: the sensor, mounting height,
level and direction, the scan format the guard takes, how to read an RPLIDAR into it, teaching
the empty cell, and the checks to make on the real arm. Neither the simulation nor a hobby
LiDAR is a certified safety device. A cell people work in needs a safety-rated scanner that
cuts the servos' power by itself.

## 1.0.0-beta.55 — 2026-12-15 — The arm no longer cooks its shoulder at rest; less going back and forth

Tried on the simulated arm set to the real arm's recordings. Not on the arm itself. 157 tests pass.

**What the real arm's own records showed** (its log and its spray recordings from beta.53 and
beta.54, the same object, an hour apart). The control loop kept its hundred ticks a second
exactly in both: the window's changes in beta.54 did not touch the arm. What changed was the
arm: after beta.53's dance and rest, the shoulder stopped 6° short of its rest pose, and the
program's hold trim pushed it on towards it with all the trim there is (4°). It went on
pushing, at 43% load, for the half hour the arm was left with the program closed. beta.54
found it at 57 °C (it had been 26–29 °C before), with the supply at 4.1 V from the load; so
the spray set off at 42% of its pace (beta.53: 51%), learnt that the hot shoulder kept up with
even less, and the shoulder cut out once while the arm stood at rest. The strokes took twice as
long and the arm was weak and wobbly.

**Now.**

- A standing joint that has been given all the trim there is (or all its load allows) and still
  stands short for two seconds is not getting there: it rests on something, or the arm is too
  heavy for it there. It is held where it is, without pushing, until it is next moved, and the
  log says so.
- A joint that ends a Rest more than 1.5° from its rest pose is held where it stopped.
- The supply is read whenever the arm stands idle with no program running, and followed both
  ways. A spray's first pace is guessed from that, not from one reading taken at the moment it
  starts (beta.54's spray started on a single 4.1 V reading).
- One coat: the tool is carried 18 cm off the face, so where its last stroke on a face ends it
  is already clear of the object's corners as the object turns (by 4 cm at the least). It
  waits there and only the gripper shuts. There is no trip back to the middle and out again for
  each face. Two coats, painted from 6 cm, still stand clear as before. On the simulated arm,
  five objects took 48–50 s each against 50–53, with two fewer moves an object and the tool
  no further off its mark (worst 12–16 mm against 15–19).

## 1.0.0-beta.54 — 2026-12-15 — The window no longer stutters or blinks while the arm moves

Tried on the simulated arm, in the window on the simulated arm, and under Wine. Not on the arm,
and not on a real Windows computer. 152 tests pass.

**What was blinking.** Each joint's card went by the servo's own "moving" flag. That flag
comes and goes many times a second on the way to a goal that the program feeds to the servo a
step at a time, so the card swapped between Moving (blue) and Holding (green), bar and all,
three or four times a second: 15 to 43 times per joint in ten seconds of dancing, up to 63 in
twenty of spraying. In the window, filmed during a dance, beta.53's cards changed colour up to
six times in thirty frames; this one's not once.

**Now.** A card says Moving while the program is driving that joint, and for half a second
after (a joint between two strokes or two dance moves is still on the move); then Holding,
once. The thin tick for where the joint is being sent stays with it for as long. The load
figure is steadied over a third of a second, so its digits and its colour no longer flicker.

**What was stuttering.** Three things. The card showed each joint as the last reading that
came in: readings come a hundred times a second, frames thirty to sixty times and never in step
with them, so a joint jumped one reading in one frame and three in the next. The gap between
frames followed what each frame cost, so it wandered from frame to frame. And every frame
worked out every square of the paint again.

**Now.** The card shows each joint as the picture of the arm does: 25 ms behind the last
reading, between two real readings, so nothing is guessed and it moves as evenly as the arm
(a joint turning evenly now moves within a count of the same step every frame; as read, its
steps ranged from 4 to 16 counts). While anything moves, the frames come at one even gap from a
short ladder (60, 45, 30, 20, 15, 10 or 5 a second), timed from the start of each frame; a
slower computer is moved to a longer gap at once and back to a shorter one only when it is well
within it. The paint's squares are kept from one frame to the next and worked out again only
when they change, at most every 33 ms. The window's copy of the program's state is taken once
a frame, not once for each part of the window.

## 1.0.0-beta.53 — 2026-12-15 — The paint is where the tool was; every corner of every face

Tried on the simulated arm (set to the real arm's recordings) and in the window on the
simulated arm. Not on the arm, and not on a real Windows computer.

**What was wrong.** With one coat (beta.52) the picture was not the arm. It drew each stroke
as a neat band along the *planned* stroke, only as long as the stroke, so the edges and
corners of a face stayed bare in the picture while the meter read 100%; and the meter itself
counted what the plan covered, with a spray taken to be exactly as wide as the plan needed.
Two things that said different things, and neither was what the arm did.

**The paint is laid where the tool really is.** In one coat there is now one thing, and it is
measured: every hundredth of a second, the tip of the tool is worked out from what the servos
read, and paint lands on the face around *that* point, as far as a spray of fifteen degrees
either way reaches from where the tool is held. On the strokes and on the turns between
them. Nothing is taken from the plan. That one grid (2.5 mm squares) is the picture *and* the
meter *and* what the arm goes back over if anything is bare: the picture cannot show paint
the arm did not lay, nor leave out paint that it did. If the arm wobbles, the edge of the
paint wobbles with it.

**The pattern covers every corner, by construction.** The face is divided into as many bands
as there are strokes, and each stroke runs along the middle of its band, the top one and the
bottom one included (they sat 1.5 cm from the edges before, with 9 cm between strokes).

- Of what the spray reaches, 72% is counted on; the rest is what neighbouring bands overlap
  by and what the arm may be off its mark with nothing left bare (1.3 cm either way, as the
  object comes).
- A stroke never stops so far short of the edge that the spray does not reach the corner
  beyond it, and the tool is held far enough off for a thin side's one stroke to reach that
  side's corners.
- This is tested as a property of the pattern, with the arm out of it: over 500 objects
  (3 to 16 cm wide, 6 to 21 tall, 0.5 to 8 thick, 1 to 16 strokes) an arm that is on its
  mark paints every square of all four faces, each of the sixteen corners checked by name.
  The test found two real gaps while it was being written (the corners of short objects,
  and of faces with many strokes); both are closed. And where too few strokes are set for
  the spray to meet at all, the meter and the Forecast say so instead of reading 100%.

On the arm as it was measured (*Fast*, the object as it comes): front 3.3 s, back 3.5 s,
each side 2.0 s; an object 50 to 53 s; the tool 4.5 to 6.1 mm from its mark on the average;
all four faces painted all over with paint laid where the tool was, and no going back over
anything. Two coats, crossed, are as they were.

**The window: colour says state, words are read.** Gone over against the rules for figures
and meters.

- *Words are in the ink of words.* "Spraying · object 1 · front" was written in green,
  as were the Dance and Spray switches' names, the dance being played and the big
  percentages. A state is now a dot of colour with its word beside it, and everything that
  is read is in the text's own ink.
- *One figure leads.* Forecast leads with how long an object takes, large; objects an hour
  and how much gets painted stand beside it, smaller, on the same line. "Not all of it" is
  said in words, with the reason, when too few strokes are set.
- *A meter is one thing.* The track a bar fills is a faint step of the bar's own colour
  (blue under blue, green under green), not grey.

145 tests (one new: the property above).

## 1.0.0-beta.52 — 2026-12-14 — A face in under five seconds; the arm's twin says so first

Tried on the simulated arm (set to the real arm's recordings) and in the window on the
simulated arm. Not on the arm, and not on a real Windows computer.

**Every face in under five seconds, and the arm is not driven any harder.** beta.51 found
that this arm gives back slower whatever is asked harder of it: its supply is what holds it.
So the seconds were taken out of the *road*, not out of the motors.

- **One coat** (Spray tab, Pattern, **Coats: One**; it is how it comes now). A wide face
  gets three strokes across and no more; a thin side one stroke down its middle. Up to
  beta.51 a wide face got eight across and then four up and down over the same paint.
- **Fewer strokes are painted from further off.** A spray is a cone: drawn back, it paints
  a wider band, as a spray gun does. With three strokes over 21 cm the tool is held 18 cm
  off the face (it was 6), where its spray is 10 cm wide and the strokes are 9 apart. The
  distance follows from the strokes by itself, and the Pattern box says what it is. The
  object therefore hangs 12 cm further out than it did: the log says where, as before.
- **The gripper opens on the way.** It opened and shut with the arm standing and waiting,
  eight times an object, over nine seconds of it. It now opens as the arm goes to a face
  and is open as the tool arrives; it shuts as the arm draws back. Nothing is painted on
  the way: paint lands on a stroke, where the tool is.
- On the arm as it was measured, at *Fast*: **front 3.8 s, back 3.7 s, each side 2.0 s**
  (they were 14, 15 and 4 to 5). An object takes **52 to 55 s** where it took 85 to 92.
  The tool is 4.5 to 6.5 mm from its mark on the average, as it was; the strokes read
  steady (0.9 to 1.4°/s); every face reads 100% painted. What a stroke may be off its mark
  and still count as painted is what it was: 1.6 cm.
- Of those 54 s the strokes are 12. The rest: 12 s the object turning (four times 3 s) and
  10 s the conveyor, which are yours on the Spray tab; 9 s getting to the faces, 10 s
  standing clear of them.
- **Two, crossed** is the loop of beta.51 exactly: eight each way from 6 cm, the gripper
  opened standing. Settings saved before this version are moved to one coat of three
  strokes, once; the object's size, the speed and the timers are left as they are.

**The picture and the arm, one to one.** The paint in the picture is laid where the servos
read the tool to be, as before. With strokes 9 cm apart the picture drew each band 8 cm wide
and left a seam between them that the meter did not have: a band is now as wide as the
spray is from where the tool is held, the bands meet, and the picture shows what the meter
counts.

**New: the arm's twin (Forecast).** Before a stroke is made, the object as it is set is
painted on a model of this arm: the same program, on servos set to what this arm's own
recordings show (how soft each holds, what it takes to set each going, how the supply sinks
as they push), a hundred times as fast as the clock. The Spray tab says what came of it:

- how long an object will take, how many an hour that is, whether all of it gets painted,
  and how long each face's strokes take;
- whenever a setting is changed, again, in a fraction of a second: fewer strokes, another
  speed, a bigger object, and the answer is there before the arm has moved;
- an object the arm cannot paint as it is set is said to be so, with the reason, before it
  is tried;
- and once the arm has made an object, what it took is held against its twin: *As
  forecast*, or *Behind its twin* (a quarter slower or more), which is an arm with
  something holding it back that the model has not got: its supply, or a joint. The log
  says so once a spray.

It writes nothing and touches nothing of the arm's: not the settings, not the log, not what
the arm has learnt. It runs on a thread of its own; the arm's loop never waits for it.

**The look.** The Forecast is the first thing under the picture: three figures to read from
across the room, and a bar for each face. The picture's line at the end of an object no
longer runs past its edge.

144 tests (two new: one coat is a few sweeps from further off with the gripper opened on the
way and all of the object painted; and the twin says what an object takes, says when one
cannot be painted, and writes nothing).

## 1.0.0-beta.51 — 2026-12-14 — Full screen on GNOME; the first object as good as the third; nothing cut off

Tried on the simulated arm (set to the real arm's recordings), on GNOME's own window manager
(Mutter 46, Wayland, run headless), on Weston, on X11 with Openbox, and under Wine. Not on the
arm, and not on a real Windows computer.

**Full screen did not work on GNOME, and now does.** It was found by running the program on
GNOME's window manager itself. beta.49 let the window go of its fixed size and asked for full
screen in the same breath; GNOME (on Wayland) takes a window's size limits only with the next
picture the window hands it, so it was still holding the window to 1280 × 832 when it was
asked, and went on holding it: full screen was granted and the window stayed the size it
was. beta.50 did exactly this on Mutter here (*"left the window at 1280 × 832"*), and beta.51
on the same Mutter fills the screen (*"Full screen: 1920 × 1080"*), out again, and in again.

- It is done in two steps a few frames apart, each way: the size is let go first and full
  screen asked for when the desktop has that; back, out of full screen first and held to its
  size after.
- A second after full screen is asked for, the log says what came of it: *Full screen:
  1920 × 1080*, or that the desktop left the window the size it was. If it ever does not
  work on some desktop, that line says what that desktop answered.
- `servoctl --fullscreen` starts it full screen (for a cell's own screen).

**The arm: the first object is as good as the third.** The arm learns each object's roads as
it paints (where each joint runs off its mark, every few millimetres), and until now it
forgot all of it when the spray was switched off. So every spray began knowing nothing, and
the first object of every spray was the roughest one: the one that is watched.

- What it learns of each road is kept (`roads.json`, beside the settings), and so is what it
  learnt of its joints (in the settings). The next spray of the same object, today or next
  week, begins where this one left off. The log says so: *the arm knows 6 of these roads
  from before*.
- It is used only on the road it was learnt on: the same object in the same place, the same
  strokes, the same speed, the joints calibrated as they were. Anything else is learnt
  afresh, and if the arm does worse with what it kept than without, that is halved, as
  anything it learns is.
- On the simulated arm (the wide panel, eight strokes, *Fast*), the first object of a spray
  had the tool 6.5 mm from its mark on the average and 24.8 at the most, with a hardest jolt
  of 72°/s. Started again with what it had kept: 4.1 mm, 15.9 at the most, 49°/s. The third
  object of the first spray: 3.9, 13.9, 48.
- **Forget what it learnt** (Spray tab, Smoothness) is for after the arm has been worked on:
  a servo changed, a screw tightened, another gripper.

**Faster: what was tried, and what is true.** The gripper opens and shuts eight times an
object, and the arm stands and waits for it each time, so it was told to do it two and a half
times as hard. On the measured arm that made an object *slower* (up to 98 s, where it takes
85 to 92) and rougher (steadiness up to 2.0, "rough", where it is 1.2 to 1.5): the gripper's
servo pulled the supply down just as the first stroke began. It was taken out again. This arm is not held back by its plan: it
is held back by its supply (5.1 V sinking to 4.0), and everything asked harder of it comes
back slower. What is in: the arm does not wait to come to rest when all that follows is the
object turning or the conveyor (half a second an object). And of each object's ~90 s, 22 are
not the arm at all: four quarter turns at 3 s and the conveyor at 10 s. Those are **A turn
takes** and **Next object** on the Spray tab, and are yours: at 1 s and 2 s an object takes
about 16 s less.

**Nothing cut off, hidden or lying on something else.** Every screen was gone over at each
text size, by hand and spraying.

- *The line at the bottom* cut a long message off with "…" (and in one place ran under the
  version number). A message that fits is shown as it is; a longer one in two rows of smaller
  letters; of one longer than that, as many whole sentences as fit, and **More in the Log**.
- *The picture in its own window* grew by itself until its bottom line was off the window.
  It now keeps to the program's window, all of it, whatever is said under it.
- *Object → Position* ran past the edge of its box (and took the line under it along).
- *What is being done* under the picture was cut short with "…"; it takes a second row.
- *The cards* stood 6 px apart one way and 18 the other, because each was 12 px taller than
  the room it was given. They are given what they take, and where the page is too short
  (the larger text, or the stop's banner) they tighten by themselves, so all six are there.
- *A page that scrolls shows it*: a thin handle that is always there, and its edge fades
  where there is more above or below. Before, a page was simply cut where the window ended.
- The table of what is on the bus is as wide as its box; Help is as tall as the window lets
  it be; the joints' names stand in line; the percentages of **Painted** stand under one
  another.

**The look.** One system, used everywhere, and no new colours.

- *A joint's bar is an instrument*: filled from 0° (a small mark) to where the joint is, with
  a knob there, in the colour of the joint's state, the same as the dot on the word beside
  it (grey free, green holding, blue moving, amber stopped, red fault).
- The degree sign after the big number is quiet; the number is what is read.
- A card stands a little off the page; the chosen one is lit from behind in blue.
- A tab that is turned to comes up out of the page in a sixth of a second.

**Still light.** No new dependency. The extra drawing is a handful of rectangles and two
gradients a frame; the roads file is about 50 kB and is written by a thread of its own, so a
slow disk never holds the arm up. The window draws only when something changes, as before.

142 tests (one new: what was learnt is there at the next spray, only on the same roads, not on
a joint calibrated anew, not from a damaged file, and can be forgotten).

## 1.0.0-beta.50 — 2026-12-14 — A panel wide enough to sweep across; the loop on time; a quieter look

Tried on the simulated arm (set to the real arm's recordings) and under Wine. Not on the arm.

**Why the arm moved "limited and crappy".** The object it was painting was 5 cm wide. A stroke
across 5 cm is over in a fraction of a second, so the arm spent its time reversing: sixteen
short jabs down each face, the shoulder stepping a centimetre between them. That is the
motion you saw, and no tuning makes a jab into a sweep.

- *The object as it comes is now 12 cm wide, 21 tall, 1.2 thick, with eight strokes each
  way* (2.6 cm apart; the spray is about 4 cm wide where it lands, so nothing is left
  between them). The strokes across are sweeps of 12 cm. Saved settings that still have the
  slim panel are moved to this one, once, with its strokes; Width, Height and Strokes on the
  Spray tab are yours to set as before (up to 16 cm wide).
- On the simulated arm an object takes 90 to 92 s (the slim one with sixteen strokes took
  87 to 89), the tool is 3.7 to 5.4 mm from its mark on the average, the strokes read as
  steady, and the supply is under 4.1 V for 0.7% of the time where it was 3.6%: the arm
  works less hard for longer strokes, because it reverses less.

**The fluctuations: motors stopping.** In your log every motor stopped at once with the
supply at 4.0 V of its 5.1 (beta.47 said so). Two things here go at that from the program's
side. The wider panel, above, keeps the supply out of that region five times as much of the
time. And the plan's clock now slows *at once* as the supply sinks towards where the motors
give up (from 81% of its resting voltage, to six tenths of its pace by 77%), instead of only
adjusting between one stroke and the next. The cure is still the supply and its lead.

**The loop is on time on a busy computer.** A tick that woke a little late made every tick
after it late by as much, so a computer busy drawing ran the loop at 86 ticks a second
instead of 100. Ticks now keep their places on the clock: 100 a second on the average,
measured on the same two-core computer drawing in software.

**Steadiness, measured better.** With long strokes the figure of beta.46 read "shaking" for
an arm that was only running behind what it was told, as every servo does. It now measures
what shaking is: a joint going *faster than anything it was asked for* in the last fifth of
a second. Against the arm's own recordings that separates better than before: 0.5 to 1.1°/s
on the runs that were let go on, 2.4 and 3.0 on the two switched off for shaking. Under
1.75 is Steady, 2.2 or more is Shaking.

**A quieter look.** The colours were the stock ones of every web dashboard, and every state
was a coloured blob with coloured words in it. Now: graphite greys carry everything; one
quiet blue marks what is chosen or pressed; green, amber and red are kept for the state of
the arm and are a little greyed; and a state is said in plain words on a neutral chip with
one dot of colour for which kind it is. STOP is still the one loud thing on the screen.

## 1.0.0-beta.49 — 2026-12-14 — Full screen fills the screen

**Full screen was the window, the size it was, in the middle of a black screen.** The window
is one size and may not be resized, and the desktop held it to that when it was asked to
fill the screen: it was given the whole screen and drew itself 1280 wide in the middle of
it. (It has done that since F11 was there; the new button made it something that gets
clicked.) Now the window is let go of its size before it goes full screen and held to it
again when it comes back, and in full screen the whole of it is enlarged until it fills the
screen: on a 1920 × 1080 screen everything is 1.3 times the size, with three cards across
where the window has two. Back in its window it is the size it was.

Tried under a window manager on a 1920 × 1080 screen, both ways, several times over, by the
new button and by F11. Not on GNOME on Wayland itself, which is where it was seen.

## 1.0.0-beta.48 — 2026-12-14 — Window buttons that look like what they do

**The window's buttons (Linux).** On a desktop that draws no title bar for a program (GNOME on
Wayland) the stand-in was three faint shapes: a dash, a square in a square and a filled
square, for minimise, maximise and close. The program now draws its own title bar on Linux:
its name on the left, which the window is dragged by, and on the right three buttons as
Windows has them: a line (minimise), a square (full screen; two squares when it is, to come
back to a window), and a cross (close), bright on the dark bar, lit when the pointer is on
them, the cross red. They have tooltips, the middle one does what F11 does, and a
double-click on the bar does the same. On Windows the system's own bar stays, which is the
one everybody knows.

**Every button gone through.** On the simulated arm, by real clicks and keys, with the log
watched: Rest, Hold and the + of a card, the speeds, Dance on and off, Spray on, By hand (M),
the paint (P), the arrow keys, STOP and Resume in the middle of it, back to the program,
Spray off, the five tabs, Help, the View menu, full screen from the new button and from F11,
and Close. Nothing was refused, nothing was logged as a problem, the loop stayed at 96 to 100
ticks a second while the window was drawn in software on two processor cores, and Close left
the servos holding. Self-calibration, Check & fix, the hardware report, the leader arm and
the rest are gone through by the 141 tests on every build.

- *One thing put right:* after a STOP while spraying by hand, the status line said "paint on"
  for a moment on Resume, though the paint is shut by a stop. It says what is so.
- *One thing to know:* STOP holds every servo where it is, the gripper too. With the gripper
  as the paint, a STOP in the middle of a stroke leaves the paint as it was, open, until
  Resume or the Spray switch. That is the standing rule (a stop moves nothing); a cell with
  a real valve on that joint may want the stop to shut it.

## 1.0.0-beta.47 — 2026-12-14 — Any computer, a long cable: the loop keeps its time, the window keeps out of its way, and a dropout says what it was

Tried on the simulated arm, and the Windows program under Wine. Not on a second real computer:
what was wrong on yours is not known from here, because its log is not here. What is in the log
of the computer the arm usually runs on is below, and it is not the computer.

**What the arm's own log shows.** Twice in four minutes on beta.44, at the same place both
times (the strokes up and down at the back, the hardest the arm works), *all six motors*
stopped answering in the same instant and were back a second or two later, with the servos'
supply reading 4.0 V where it reads 5.1 V with nothing asked of it. One motor falling silent
is a cable; six at once with the voltage a volt down is the servo power dipping until the
motors restart. No wire is too long for the signal to be on time (5 m of wire is 25
billionths of a second), but every metre of a power lead loses volts in proportion to the
current, and the arm draws most exactly when it most needs them. The same log shows the
board being connected twice, a second apart, every time the program started.

**Changed.**

- *A dropout says what it was.* When several motors go silent together the Log says which
  it was, from what their supply read just before: the servo power dipping (and what to do:
  the supply at the arm on a short thick lead, the long cable being the USB one), or the
  data lead with the power steady (USB over its length, which wants a cable with a repeater
  in it). **Setup, Connection** counts both since the program was started, with lost boards,
  replies asked again, the lowest the supply has read, and how this computer keeps time.
- *Connected once.* The window asked for the board as it opened and the loop had often found
  it already: it was dropped and opened again. Not any more. A board that goes away is
  looked for every second, where it was every two and a half.
- *The loop keeps its time on Windows.* Since Windows 10 (2004) a program that does not ask
  gets the system's coarse timer, and a wait of 10 ms comes back after 15.6: the loop that
  should run a hundred times a second runs sixty-four, unevenly. The fine timer is asked
  for, Windows is told not to take it away when the window is covered, and the thread that
  talks to the servos goes ahead of the one that draws. On any system, a computer whose
  waits run well over has the end of each wait watched on the clock instead.
- *The window keeps out of the way.* It drew a hundred times a second whenever the arm
  moved, whatever that cost. It now measures what a frame costs this computer and waits at
  least three times that before the next: sixty a second on a fast one, as many as it can
  afford on a slow one, ten a second standing still. On a computer that takes a twentieth
  of a second over a frame with the picture in it, the Spray tab is given without the
  picture (**Show it all the same** brings it back); the arm, the meter and the rest work
  the same.
- *A slow window is not a frozen one.* A held key was let go if the window said nothing for
  three tenths of a second, which a slow computer's window cannot help doing. It is now
  given three of its own frames, a second and a half at the most.

**What no program can do.** Hold the servos' voltage up. If the 5 m is the lead from the
supply to the arm, that is the instability, and the cure is where the supply stands. If the
5 m is USB, it is at the limit of what USB allows, and a plain extension at that length is
where boards "disconnect": an active cable.

## 1.0.0-beta.46 — 2026-12-14 — Is it shaking? A number for it. Bare patches gone over by itself, the film, a turntable, operator mode, a production record

Tried on the simulated arm only, and under Wine for the Windows program. The steadiness
figures, though, are taken from the real arm's own recordings.

**Steadiness: "shaky" as a number.** An arm that shakes is one whose joints do not go at the
speed they are asked for: they stand, are thrown, stand again. So on every stroke the speed
of each joint over the last twentieth of a second is set against the speed it was asked for,
and the average of the worst joint's difference is the roughness, in degrees a second. Run
over the recordings this arm has made of itself: the runs that were let go on for an hour
read 5.3 to 5.7 on the strokes across; the two runs that were switched off after twenty
seconds for shaking (beta.43 and beta.44) read 12.1 and 11.0. So on the strokes across,
under 8 is **Steady**, 10 or more is **Shaking**. The Spray tab (Measured) shows it as it
goes, the Log says it for every object, and beta.45 reads 6 on the simulated arm where
beta.44 read 13.

- *Acted on:* an object whose strokes across read as shaking has the next object's given
  more time (88% of their pace, then 88% of that, never under 60%), and the Log says so.
- *Not acted on:* the strokes up and down. The runs that were let go on read anything from
  5.9 to 15.1 there, so there is no line to draw yet: the figure is shown, and that is all.
- The lowest the servos' supply has read on the object is shown beside it. On this arm that
  is the ceiling: 4.0 V with three joints pushing. No program mends a supply.

**Bare patches are gone over by the arm itself.** When the strokes of a face are done and the
meter finds some of it bare, the arm goes over those patches before it leaves the face: up to
six short strokes (across; up and down on a narrow side), the paint shut between them. Once
for each face of each object. What it still cannot reach is left for By hand. Spray tab:
*Go over bare patches by itself* (on as it comes).

**The film.** Covered or bare is not the whole of it: the spray stays open through the turns
at the ends of the strokes, where the tool goes slowest, so the coat is heaviest there. The
meter now keeps how long the spray has stood over every square, and Painted says how much of
what is painted has under half the average coat and how much has over twice. Shutting the
paint for every turn would even it, and the gripper is too slow for that (a quarter of a
second each way, on turns that take as long): it wants a valve, which this arm has not got.

**A motor for the object.** If the cell has a motor on the arm's own bus that turns the
object (a joint beyond the arm's six), *Spray, Object, Turntable* names it, and it is turned
a quarter of a turn each time the object is, in the time a turn takes, by hand too, and back
to its first place for the next object. Where it rests is where the object's front is
towards the arm, and it needs three quarters of a turn of travel above that.

**New motors numbered by the arm.** Every new motor answers on ID 1. On an arm that keeps ID
1 free, a new motor is given the next free ID as it is found, added, and measured: nothing
to do but plug it in. *Setup, Give a servo a new ID, Keep ID 1 free for new motors* moves
the arm's own ID-1 joint to the next free ID (it keeps its name, its place and its
calibration) so that this works from then on. That is a write to that motor's ID, the same
one the Assign button makes: do it with the arm at rest.

**Operator mode.** *Setup, Operator mode*: with a PIN set, the window opens locked. Locked,
it has the Spray switch, Rest, STOP, the picture, the meter, the tool by hand and the
production count, and nothing that changes how the arm is set up: the cards are greyed, the
other tabs are gone, and anything else that is tried is refused with a line saying why.
Against slips, not against people: the PIN is kept as it is typed.

**A production record.** Every object the spray finishes is a line in `production.csv`
beside the settings: when, how long it took, how much of it and of each face is painted,
how much by hand, how even the film is, and how steady the arm was. The Spray tab says how
many were made since the program was started, how many painted all over, and the average
time.

**Not done, and why.**

- *A camera that checks the paint.* It needs a camera in the booth and a way of telling
  paint from part in its picture; neither is here to be tried. The meter still counts where
  paint should have landed.
- *A motor for the conveyor.* It would have to run a servo as a wheel, which is another
  mode with another meaning for what is sent; nothing is sent on a meaning that has not
  been seen on the real servo. The conveyor is still timed, or by hand.
- *A table the tool may not go under.* The arm rests with its tool 2.6 cm up: a floor would
  fight its own rest pose.
- *Windows on a real computer, and a signed program.* The first needs a Windows computer,
  the second a certificate that is bought. And the supply, and a switch in the servos'
  power, are hardware.

## 1.0.0-beta.45 — 2026-12-14 — Steady again; calibrated by itself; a meter for the paint, and the tool by hand

Tried on the simulated arm only (set to the real arm's own recordings), and under Wine for
the Windows program. Nothing is written to a servo that was not written before; one thing is
*read* that was not: an idle bus is asked who is on it every four seconds (a broadcast ping,
the same one that is sent on connecting).

**The shaking.** The real arm was switched off after about twenty seconds on beta.43 and
again on beta.44, and its recording of the second time shows why. It was not the arm as a
whole: it was the short strokes across the front, which beta.43 had set to half a second
each. At every step down a row the shoulder's goal was moved by about two degrees at once
(20 to 26 counts: what is kept for each way a joint goes changing over, with the push for a
joint that stands on top of it), and the shoulder was thrown at 38 to 45°/s, the elbow at up
to 44°/s, to go down one centimetre; the tool was 8 mm off its mark there where it had been
5. On the strokes up and down, the same recording shows the new push doing what it was
meant to (the elbow going within a tenth of a second where it had stood for half a second),
so that is kept. Changed:

- On the strokes across, one thing is kept for both ways a joint goes, so nothing changes
  over at a turn; and no joint is pushed for standing still there (a step down a row is over
  before a joint can be said to stand).
- Those strokes have 0.7 s each again, as in beta.42, and the gripper goes at the speed it
  had then.
- What a joint took to get going the last time is put on over six hundredths of a second,
  not at once.

On the simulated arm, on the strokes across: the shoulder's top speed 29°/s where beta.44
had 50, the elbow's 38 to 41 where it had 56 to 62, the wrist's 26 where it had 41 to 44;
what the shoulder is told changes by under one count a tick where it jumped by 15. That is
as calm as beta.42 was on those strokes, or calmer. The price: an object takes about 88 s
where beta.44 took 82 (beta.42: 104), and on the strokes across the tool is a millimetre
or two further from its mark. The strokes up and down and the moves between faces are as
fast as in beta.44.

**Plugged in and ready.** A calibration was always stored in the motors as well as in the
settings file, but only the file was read. Now the motors are:

- *An arm that was calibrated once is calibrated everywhere.* On a computer that has never
  seen it, with no settings at all, its zero and its travel are read out of its motors as
  it is plugged in. Nothing is measured again and nothing moves. Where it lies then is taken
  as its rest pose (as self-calibration takes it), and a joint that rests at the high end of
  its travel is shown reversed, so that "up" is away from rest, as on the arm this was
  written for.
- *The motors are believed over the file.* A joint calibrated on another computer since is
  taken as its motor has it. A joint whose motor holds no travel, and not the zero that is
  saved for it either, is a new motor in an old one's place: the saved numbers described a motor that is gone,
  and are dropped before they send the new one somewhere it cannot go.
- *A new motor is calibrated without being asked.* A motor with no calibration in it and
  none saved for it (a new arm, a replaced motor, one more on the chain) is measured by the
  arm itself, only that motor, eight seconds after it is found. A bar across the top of the
  window counts down, with **Do it now** and **Not now**; the stop holds it. It waits while
  the arm is driven or busy. Setup has a switch for it (*Calibrate new motors by itself*).
- *Any number of motors.* A motor answering on an ID the arm does not have is added as one
  more joint: on connecting, on a scan, and within a few seconds while the arm stands idle.
  One you take off the arm in Setup is not put back behind your back.

What it cannot do: two motors that answer on one ID cannot be told apart by anything sent
down the wire. New motors are sold as ID 1, so one that is added to an arm that already has
an ID 1 has to be given its own ID first, alone on the bus (Setup, as before). And a rest
pose is not stored in a motor: on a new computer it is where the arm lies when it is plugged
in (Setup, Rest pose, changes it).

**How much is painted.** The Spray tab has a meter: the share of the object that is painted,
and of each of its four faces, green when a face is painted all over. Paint is counted where
the spray is open over the object while the tool is with its mark, in squares of 2.5 mm; a
pass that was left out, or one the arm was too far off its mark on, leaves its squares bare
and the face under 100%. The Log says of every object whether it was painted all over.

**By hand.** With the spray on, **By hand** (or **M**) makes the program wait and gives you
the tool: the arrow keys take it over the face that is towards the arm (Shift: slowly), on
the plane it paints from and never off the face; **Open the paint / Shut the paint** (or
**P**) opens and shuts the gripper, which is the paint; **Turn the object** (or **O**) brings
the next face round. What is still bare is tinted blue in the picture, and what you paint is
counted in the meter as painted by hand. **M** again: the paint is shut, the object goes
back round to where the program had it, and the program takes up at the stroke it was on,
at the pace it had. Space stops everything, as always. Not while the object is turning or
the conveyor is moving: there is no face in front of the arm to paint then.

**The simulated arm** (`--mock`) keeps its calibration from one run to the next as a real
arm does, so it is calibrated once, by itself, the first time it is started. Started with
the settings of a real arm, it is that arm: each joint with the zero, the travel and the
rest pose saved for it.

## 1.0.0-beta.44 — 2026-12-14 — One file for Windows, one for Linux, nothing to install

Nothing in how the arm moves is changed. The Windows program was run here under Wine (as
Windows 10) on the simulated arm; it has not been run on a real Windows computer, nor with
a real servo board on Windows.

**The Windows program is in the download.** Until now the zip had no `servoctl.exe`: it had a
script that built one, for which Rust and the Visual Studio build tools had to be installed
first. That was the only reason anything had to be installed, and it is gone. `windows\servoctl.exe`
is one file of 8 MB. It carries its own C runtime and asks Windows for nothing but what
Windows 10 and 11 have themselves (`kernel32`, `user32`, `gdi32`, `opengl32`, `setupapi` and
the like): no Rust, no Visual C++ redistributable, no installer. Double-click it. It now has
the program's icon and its name and version, as Explorer shows them.

**If its window cannot be opened, it says so.** The program draws with OpenGL, which comes
with the graphics driver. On a computer with no graphics driver (a fresh Windows using its
basic display driver, or a Remote Desktop session) a double-click used to do nothing at all.
Now a message says what is wrong and where Windows Update has the driver.

**The Linux program runs on old systems too.** It was built on Ubuntu 24.04 and asked for
that system's C library (glibc 2.39): on Ubuntu 22.04, Debian 12 and anything older it did
not start. It is now linked against glibc 2.17, which every desktop Linux since about 2014
has, and needs nothing else but `libudev`, which they all have.

**Taken from computer to computer.** A folder called `servoctl-data` beside the `windows` and
`linux` folders (or right beside the program) is where the program keeps everything if it
finds it: the arm's calibration and settings, the log, the recordings. Nothing is then kept
on the computer, so the whole download can live on a USB stick and the arm is ready on any
Windows or Linux computer the stick and the board are plugged into; the Log says so when it
starts. Without that folder everything is where it was (`%APPDATA%\servoctl`,
`~/.config/servoctl`). To carry an arm that is already calibrated, copy its `arm.json` in.

**What still has to happen once on a computer, and why.**

- *Linux:* the first time, `linux/run.sh` or the **Fix access** button, with your password.
  Linux lets no program open a USB serial port until the user has been given leave; no
  program can give itself that.
- *Windows:* the first time it is started, Windows may say "Windows protected your PC"
  (**More info**, then **Run anyway**): the program is not signed with a paid certificate.
  And the board's USB chip needs its driver. Windows 10 and 11 have it or fetch it from
  Windows Update by themselves when the board is plugged in; a computer with no internet
  and a chip Windows does not know needs the chip maker's driver once.
- Windows 7 and 8 and 32-bit Windows are not supported: the tools this is built with no
  longer are.

**For building it yourself.** `.cargo/config.toml` makes any Windows build carry its C
runtime (so the one from the GitHub workflow needs no redistributable either); the README
has the two commands that build the Windows program on Linux and the Linux program for old
systems.

## 1.0.0-beta.43 — 2026-12-10 — Let go: as fast as the arm really goes

Tried on the simulated arm only, set to the real arm's own recordings. What is sent to the
servos is the same kind of thing as before (a goal position for each, a hundred times a
second); no register is written that was not before.

**Why beta.42 was slow, from the arm's own recordings.** It sprayed 62 objects in an hour and
three quarters, at 104 s each, where beta.41 took 111: hardly faster. Of those 104 s:

| | seconds |
|---|---|
| Strokes up and down, with the bits between them | 32 |
| Strokes across and the turns between them | 23 |
| Moves to a face, clear of it, to rest | 20 |
| The object turning (4 × 3 s) and the conveyor (10 s): the times set on the Spray tab | 22 |
| The gripper opening and shutting (8 × 1.05 s) | 8.5 |

- *The strokes up and down were held at 45% of their pace by two rules of beta.42 that were
  wrong for this arm.* It gave a kind of stroke more of its pace only if no joint had pushed
  with more than 60% of what it has, even for a moment, and only while the supply stayed
  above 84% of what it reads at rest. On these strokes the elbow, as it sets off against the
  arm's weight, pushes harder than that for a moment at any pace, and the supply reads 4.0 V
  at its lowest at any pace. So the share never moved.
- *And the arm is rougher slow than fast.* By chance the last spray began at 72% (the supply
  was read while the arm was still moving, 4.6 V, and taken for a supply that had changed).
  At 72% the same strokes took 20 s, not 33; the tool was 3.9 mm from its mark on the
  average and 12.7 at the most, not 4.5 and 30.5; the hardest any joint pushed was 70%, not
  99%; the supply's lowest was the same 4.0 V. Being held back made it worse.
- *Why: a joint that creeps is held up more than one that runs.* 31 cm out and 13 cm up, the
  elbow crept at six degrees a second under two thirds of its push for a fifth of a second,
  then ran at thirty under half. And the program made it creep: on a stroke the plan stands
  for a joint that is behind, and a servo this soft pushes harder only as its goal gets
  further ahead, so the plan waited for the joint while the joint waited for the plan.
- *The strokes across have room to spare*: no joint pushes with a third of what it has on
  them, and the supply stays above 4.5 V. They were slow because a short stroke was given
  0.7 s with its turn.

**A joint that is asked to move and creeps is set going at once.** While a joint is behind
and standing, or going at under a third of the speed it is asked for, its goal is put further
the way it is to go, quickly, until it is going as asked; then that is taken off again, so
that it sets off and does not leap. What it took is remembered for that joint and that way,
and most of it is there from the first moment the next time. It never asks a servo for more
than nine tenths of its push in all, and it is given up after six tenths of a second (a
joint that has not moved by then is not held by its own gears). On strokes and on moves.

**The pace is put back by what the joints push for a while, not for a moment.** After any
leg on which no joint was waited for, none kept pushing with more than 70% (evened over
three tenths of a second) and the supply (evened too) stayed above 76% of the most it has
read, the share goes up; after one on which a joint kept at 80% or the supply sank below
70%, it comes down a little. 80% is what the servo itself cuts out at when it lasts. The
supply at rest is now the most it has read, not what it happened to read as the spray began.

**Faster where there was room.** At the fast pace a stroke across with its turn has 0.5 s at
the least (it had 0.7); the gripper goes at 240 degrees a second and is set going twice as
hard (a hand carries nothing), and is given a tenth of a second to come to rest, not a
quarter.

**On the arm as it was measured** (the same panel, sixteen strokes, the fast pace):

| | beta.42 | beta.43 |
|---|---|---|
| From where the real arm's settings stand today (69% up and down, 63% on moves) | 88 to 89 s | 82 to 83 s |
| From the 44% and 40% it was held at | about 100 s, staying there | 99 s the first object, 88 the fourth, 85 the eighth |
| Tool from its mark, on the average | 3.4 to 3.9 mm | 3.0 to 3.3 mm |
| Strokes across and their turns | 23 s | 16 s |

The simulated arm is a little kinder than the real one: at 72% it does an object in 88 s on
beta.42 where the real one took 93. So expect the real arm some seconds over these figures,
not at them.

**What is left, and is not the arm's.** 22 s of every object is the four turns and the
conveyor, as set on the Spray tab (*A turn takes*, 3 s; the conveyor, 10 s). They can be set
to 1 s and 2 s, which takes 16 s off every object. And the strokes up and down stop at about
70% of the fast pace because of the supply: three joints push at once there and it reads
4.0 V. No program gets past that; a supply that held its voltage would.

**What is not known.** None of this has run on the real arm. At 72% the real arm has done one
object, not sixty: whether it cuts out or drops off the bus more often there than it did at
45% (once, and twice, in that hour and three quarters) is not known. If it does, the Log will
say so, and the arm now backs off by itself: a pass that has to be broken off (a servo cut
out, the board dropped, a joint could not get there) leaves that kind of stroke a tenth less
of its pace, and what it was going at is not climbed back to for a good while.

## 1.0.0-beta.42 — 2026-12-10 — Faster, and straighter along a stroke

Tried on the simulated arm only: this time on one set, joint by joint, to what the real arm
recorded of itself. What is sent to the servos is the same kind of thing as before (a goal
position for each, a hundred times a second); no register is written that was not before.

**What the real arm's recording says.** beta.41 writes the first five minutes of every spray
to a file, tick by tick, and the arm sprayed for an hour with it: 29 objects, 110 to 117 s
each, the tool 1.6 to 2.8 mm from its mark on the average. So it does follow now. The
recording also shows why it was slow, and where it was not smooth.

- *The servo is soft.* On five of the six joints what a servo reads as its load is 0.75% for
  every count it is from its goal, to within a hundredth, whatever its speed: all its push at
  133 counts, which is 11.7 degrees. A joint lifting the arm at an ordinary speed with 40% of
  its push is therefore five degrees behind its goal, and in no difficulty.
- *The program took that for falling behind.* A joint three and a half degrees behind on a
  move was waited for and the moves' share of their pace taken down. It sat at 40%, the least
  there is, for the whole hour; the strokes up and down at 44%. Yet on those strokes, where
  it works hardest, the elbow pushed with 26% of what it has on the average (68% or less for
  all but a twentieth of the time). What beta.41's
  notes said ("a joint that cannot do what it is asked … which no program mends") was too
  strong: for most of what was slow, the program was the reason.
- *A stroke up and down began with a joint standing still.* A joint that has stopped takes two
  or three times the push to start that it takes to keep going, and more against the arm's
  weight than with it. The shoulder stood for about half a second at the start of a stroke
  until its goal was more than two degrees ahead, then leapt. Along those strokes the tool was 8.8 mm
  ahead of or behind its mark (as a spread; 36 at the worst), against 1.4 mm to the side.
- *The supply.* It reads 5.1 V with nothing pushing and sinks by three quarters of a volt for
  each servo's worth of push: 4.6 V on the average on the strokes up and down, 3.8 to 4.0 at
  the lowest.
- *The warnings were false.* The Log says 132 times that the wrist or the elbow was at 60 to
  70 °C, and once that the gripper was at 150. In the minutes recorded every servo is between
  27 and 39 °C: one reading in a few hundred comes back wrong. The same with the voltage
  (2.4 V for a hundredth of a second), and the supply is said to be sagging 8,300 times.

**Each joint is told what it takes to go the way it is going.** What a joint stands short by
was added to its goal slowly, one amount for both ways. After every turn it was the wrong one,
and the joint stood until it had been made right. Now it is kept for each joint for each way
of going, on each kind of stroke, and is on the goal already as the plan turns the joint
round (it goes over from the one to the other as the plan slows through the turn, never at a
jump); with a little more at the moment a joint is set off from rest, found the same way. It
is learnt from a joint going slowly only: what one going fast is behind by is its lateness,
which telling it ahead is for. A joint the plan holds still is left alone within the play of
its gears, where chasing it made it hunt from side to side.

**The moves go by how hard the joints push.** A move between faces is slowed only for a joint
pushing with nearly all it has (or one far further behind than any push explains), and the
moves are given more of their pace after each one on which no joint pushed with more than 60%
and the supply held. A stroke still waits for a joint that is behind where the plan has it,
as it must for the picture and the arm to be one; but it is given its pace back sooner (after
any stroke on which no joint was near being waited for), and the share at which a joint last
fell behind is not climbed back to. So an arm left at 40% by an earlier version finds its way
up within a few objects, by itself.

**On the arm as it was measured.** The same panel (5 by 21 cm), sixteen strokes, the fast
pace, beginning at the shares the real arm's settings held:

| | beta.41 | beta.42 |
|---|---|---|
| An object | 111 s | 105 s the first, 91 to 93 s from the fourth |
| of which the moves between faces | 25 s | 14 s |
| Tool from its mark, on the average | 2.4 to 3.1 mm | 2.4 to 2.8 mm |
| Up and down: ahead of or behind the mark (spread) | 2.4 to 3.5 mm | 1.9 to 2.4 mm |
| Up and down: to the side | 1.0 to 1.3 mm | 0.6 mm |
| Up and down: off the face | 1.0 to 1.4 mm | 0.8 to 0.9 mm |
| Share of the pace: strokes up and down, moves | 44%, 40% | 57%, 73% |

(beta.41 on that simulated arm takes the 111 s the real one took, with the tool as far from
its mark as the real one's was: that is what the simulated arm was checked against.) At the
medium pace an object takes 101 s where it took 120; at the slow one 125 where it took 150.

**What holds it at 57% on the strokes up and down is the supply.** There the shoulder, the
elbow and the wrist all push at once, the elbow with six tenths of what it has, and the
supply reads 4.1 to 4.2 V. Nothing is given more of its pace below 84% of what the supply
reads at rest: what is left then is the margin against a servo cutting out, which the elbow
did three times in that hour. A supply that held its voltage under load would let those
strokes go faster; the program cannot make one out of this one.

**A stroke across a narrow face** has 0.7 s with its turn at the fast pace, where it had 0.8.

**One wild reading is not believed.** What is shown, warned of and acted on for a servo's
temperature and voltage is the middle one of its last five readings. A servo that really is
hot is still named, three hundredths of a second later. The supply is said to be sagging once,
and not again until it has read right for two minutes.

**What is not known.** None of this has run on the real arm. The simulated one agrees with
the recording in how hard each joint pushes, how far it is from its goal and what the supply
reads on the strokes across, the turns and the moves; on the strokes up and down it has only
been compared at the pace the real arm went at. The elbow stops 69 counts short of where it
is sent at rest and hardly pushes there: its readings fit a servo holding itself to its own
angle limit, which would be harmless, but that is a reading of the numbers and has not been
checked. And where each joint's zero is on this arm is taken from the SO-101's published
measurements: an arm built a little differently would bend a stroke that the recording shows
as straight, because the recording is worked out from the same measurements.

## 1.0.0-beta.41 — 2026-12-09 — The picture and the arm are one

Tried on the simulated arm only. What is sent to the servos is the same kind of thing as
before; goals no longer carry a speed unless that is switched on (see below).

**What the real arm's log says of beta.40.** It sprayed for 39 seconds. Its servos read 4.7 V
standing and 4.4 V working, down to 3.5 in dips. Within those 39 seconds the arm had been taken
down to a quarter of its pace on the strokes up and down and on the moves between faces, and
even so the elbow twice stood still for a second with its goal eight degrees beyond it and was
given up on ("cannot get to its place"). Meanwhile the picture went on painting. So the
picture and the arm did part, and there were faults of the program in that, which are mended
here; and there is a joint that cannot do what it is asked at that voltage with what the arm
holds, which no program mends.

**The mark no longer runs on without the arm.** On a stroke the plan only ever slowed for a
joint that was behind, to three tenths of its pace at the least, and it took a third of a
second over slowing. On the simulated arm, with the elbow stopped dead on a stroke up, the
mark was 8 cm further on and 7 cm from the tool four tenths of a second later. Now the plan
slows at once and stands still for a joint 4.5 degrees behind: in the same test the mark stops
2.5 cm from the tool and stays there. A joint that is still coming, however slowly, is waited
for. One that has not come any nearer for a second and a half is given up: the Log names it
and says how far short it was, how hard it was pushing, on what voltage and where the tool
was, and the spray goes on from the next pass.

**The picture paints only what the arm painted.** The paint in the picture used to follow the
plan. It now follows the arm: the spray tells the picture how far the tool's tip (as the
servos read it) is from its mark, and paint is laid only while the cone covers the mark
(within 16 mm). What the plan goes over with the tool further off than that stays bare; so
does a pass that was given up. A pass taken up again and painted is painted.

**A pass the arm cannot do is not tried for ever.** When a joint lets go on a pass (its servo
cuts out under the load), the spray waited for it and began that pass again, and again, without
end. It now begins it again twice; the third time that pass is left out, said, and the spray
goes on.

**Goals with a speed ("Glide between goals") now come switched off.** On this arm the program
found in every session of more than a minute that the servos fell behind with it and gave it
up for that session, then tried again the next time it was started. There was a fault in it besides: a joint that
had fallen behind was held to the speed of the plan, which had slowed down to wait for that
very joint, so it could hardly catch up. A setting saved with it on is taken to be the old
default and switched off; switched on by hand it stays on, a joint that is behind is now
given the speed to catch up, and if the servos fall behind all the same it switches itself
off for good.

**The pace the arm keeps (beta.40) is not taken below four tenths** (it was a quarter): a
joint that cannot get there at four tenths of the pace is not short of speed.

**Every spray writes itself down.** The first five minutes of each spray go into a file in
the `sessions` folder beside the settings (`spray-<date>.csv`; the last three are kept):
every tick, what each joint was told, where it read, how hard it pushed and on what voltage,
where the tool was and where its mark. When the arm has not done what the picture showed,
what it did do is on file.

**What this does not do.** If the elbow cannot lift what the arm holds at 4.4 V, it still
cannot. By a rough reckoning from the published weights of the SO-101's parts, the bare arm
painting this panel takes about four tenths of what its shoulder and its elbow can hold at
that voltage, and every 100 g in the hand takes about three tenths more of the shoulder's.
The gripper stands 43 degrees from shut, so it is holding something. The picture will now
show such passes bare and the Log will say why; a supply that holds 5 V, or less weight in
the hand, is what paints them.

**For trying it without an arm:** `SERVOCTL_MOCK_JAM=3:140:150 servoctl --mock` makes the
third joint stick from 140 s in to 150.

## 1.0.0-beta.40 — 2026-12-09 — The arm is run at the pace it keeps up with

Arm mechanics only. The object, the strokes, the conveyor, the picture and the tab are as in
beta.39. What is sent to the servos is the same kind of thing as before (positions a hundred
times a second, the same registers); what changed is how fast the plan is run.

Tried on the simulated arm only, as always. But this time the simulated arm was set up from
this arm's own log, and it then shows the same figures the real one logged.

**What was wrong.** The log of the real arm (beta.36, 38 and 39) says its servos read 3.3 to
4.4 V where they should have 5: over a hundred warnings in two minutes of spraying. At that
voltage a servo rated at 7.4 V has a little over half its speed and, by a rough reckoning of
the arm's weight, about half of the strength it would have left over to move with at 5 V.
Every pace was set for an arm with its full supply. Sent at that pace all the same, each joint that carries the arm fell
behind its setpoint, ran flat out after it and stopped with a jolt when it caught up, stroke
after stroke: the real arm logged the tool 11 mm from its mark on the average and 88 mm at the
most on the front. The simulated arm, given weight and 4.0 V, does the same (7 and 60) and
shows the jolts: a joint's speed changing by 45 to 65 degrees a second within a twentieth of
a second, again and again. beta.39's "smoother" was measured on a simulated arm with its full
supply, which this arm has not got: on this arm it was not smoother, and the short strokes
across the slim panel can only have made the fidgeting worse.

**The pace the arm keeps.** The spray now runs the strokes and the moves at a share of their
pace: the same movement, more slowly. The share is first guessed from the voltage the servos
read (nothing off at 5 V or more; about half at 4.2), then found from the arm itself: taken
down while a joint is falling behind, put back a little after each stroke on which none was.
It is kept separately for strokes across, strokes up and down and the moves between faces,
saved with the settings, and used again the next time if the voltage is about the same. On
the simulated arm at 4.0 V with weight on it, at Fast: the tool 1.4 to 1.9 mm from its mark
on the average and 9 at the most (it was 7 and 60); the hardest jolt 15 degrees a second on a
stroke and 12 on a move (45 and 65 in beta.39; 53 and 62 in beta.25 on the same arm). An
object takes longer for it: about 1 min 40 s at 4.2 V at Fast where it took 1 min 12 s. An
arm that keeps up is not slowed at all.

**Short strokes are given the time of long ones.** Across a panel 5 cm wide a stroke was over
in four tenths of a second, sixteen of them down the face: the arm shook its way down. A
stroke with its turn now has a least time (1.5 s at Slow, 1.1 at Medium, 0.8 at Fast), and a
face of shorter strokes is run as slowly as that takes. On any arm the tool is pushed a third
as hard on those strokes as before.

**A gripper that cannot shut is left alone.** The log has "gripper cannot get to its place"
sixteen times in two minutes: it is holding something, and at every face it stood pushing
against it for a second, which heats it and pulls the supply down for the joints that carry
the arm. It is now found out once; from then on it is sent only as far as it got, and the
loop is not held up for it. The same for the roll. It is said once in the log, not as a
problem.

**The Spray tab says so.** Under *Measured*: "This arm is run at 51% of this pace up and down,
49% across and 53% between faces: what it keeps up with." Nothing is shown for an arm that
runs at the full pace.

**What the program cannot do.** It cannot give the servos voltage. With a 5 V supply that
holds 5 V under load (and its plug firmly in the board) the arm goes at the full pace by
itself; with this one it is smooth and slower. The log also has all six servos dropping off
the bus at once now and then: that is the supply dipping too, and asking less of it makes it
rarer, not impossible.

**For trying it without an arm:** `SERVOCTL_MOCK_VOLTS=4.2 SERVOCTL_MOCK_VOLTS_AFTER=120
servoctl --mock` gives a simulated arm whose supply sags two minutes in (after it has been
calibrated).

## 1.0.0-beta.39 — 2026-12-09 — A conveyor of five objects, only the object painted, smoother moves

Tried on the simulated arm only: not on a real arm, not on Windows, not on a real graphics card.
The first time on a real arm, run it with nothing hung in front and a finger on Space.

**The conveyor.** Five objects hang on a closed loop of rail: through the booth from the arm's
left to its right, round behind the booth and back. A loop of the spray is now one object.
When its four faces are done the arm goes to rest and stays there while the conveyor carries
that object out to the right and brings the next one in from the left; only when that is over
does the arm go to the front of the new object. It never sprays with no object in front of it.
*Next object* on the Spray tab is how long the conveyor is given (10 s as it comes, 2 to 60).
With *Moved: By hand* the arm waits at rest until you press **Next object**, as it waits for
**Turn object** between faces. Space holds the conveyor leg where it is like any other, and
Enter carries it on. *Loops* is now *Objects*: until off, 1, 5 or 10. Each object in the
picture keeps the paint that was put on it as it goes round; one that comes round a second
time is painted over its first coat.

**The program has no motor for the object or the conveyor.** "By itself" means the arm keeps
time: it waits so many seconds and the picture moves meanwhile. If your conveyor is slower
than the time you set, the arm will start before the object is there: set the time with room
to spare, or use *By hand*.

**Only the object is painted.** Until now a stroke across ran to the edge of the face and the
turn to the next stroke was made beyond it, out in the air. Now every stroke stops short of
the edge (1.5 cm at most, less on a small face) and turns there: the tool's mark never leaves
the face, on any face, at any speed. A test holds it to that for every tick of a loop.

**The strokes up and down are spaced like the strokes across.** There used to be as many up
and down as across, whatever the shape: twelve up and down a panel 5 cm wide lay 3 mm apart,
which no arm of this size can follow and no spray gun needs. Now the strokes up and down are
as far apart as the rows are. The panel as it comes gets 12 across and 3 up and down on its
front and back, 2 up and down each side. A loop of it takes about 1 min 20 s at Medium,
including the four turns and the conveyor (it was about 1 min 50 s without a conveyor).
*Strokes* still sets how close they are, both ways.

**Show the arm where the object is.** *Position* on the Spray tab is *Automatic* (the program
works out where this arm paints all four faces best, as before) or *Shown*: bring the tip of
the tool to the middle of the object's front, by the keys or by hand with the motors let go,
and click **Set from the tool**. The arm takes from its own joints how far out the object
hangs, how high, and which way the base faces it, and lays the strokes there. If the arm
cannot paint all four faces of an object in that place it says so and keeps what it had.

**Smoother between faces.** The moves that are not strokes (to a face, clear of it, to rest)
used to give each joint a goal and a speed and leave it to get there; now all the joints
follow one timed movement together, its start and its stop rounded off, so nothing is
started or stopped with a jerk. The strokes themselves are planned twice as finely (every millimetre), and with the
turns inside the face the hardest any joint is asked to change speed fell from 682 to
393 °/s² on the test board. What is sent to the servos is the same kind of thing as before:
positions, a hundred times a second, with the same speed registers.

**The picture.** Soft shadows on the floor under the booth, the platform, the conveyor, the
objects hanging outside the booth and the things about the shop; the floor darker at the
foot of the walls and of what stands on it; lamps hung from the roof beams with a brighter
floor under each; the corners of the picture a little darker. All of it is a few dozen flat
shapes more: the shapes of a frame are still worked out in under a millisecond on the test
machine. The conveyor has its
trolleys, its posts and a slot in each side of the booth where it goes through; whatever part
of it would stand between the camera and the cell is left out, as the booth's walls are. The
arm is drawn as it always was.

## 1.0.0-beta.38 — 2026-12-09 — The cell and the panel as in the team's model

The arm is drawn as before and the loop is the loop of beta.37: front, left side, back, right
side, the object turned between them, the arm standing clear while it turns. What changed is
the object as it comes, and the picture round it.

**The object is the model's panel: tall and slim.** As it comes it is now 5 cm wide, 21 cm tall
and 1.2 cm thick (it was 9 by 18): about the shape of the panel in the team's cell, and as tall
as an SO-101 can paint. An object saved by beta.37 is replaced by this one once; from now on
what you set is kept. A loop of it takes about 1 min 50 s at Medium. On a panel this slim the
strokes up and down lie closer together than the strokes across (twelve of each over 5 cm and
over 18): *Strokes* and *Width* are yours to change.

**The booth is the model's booth, at this arm's size.** A wide doorway with a dark frame, about
three times as wide as the panel and a little taller; the panel hanging in it from just under
its top to just over the booth's floor; tan filter panels on the back wall showing either side
of the panel, and two more let into the booth's right side; the door left of the middle of the
front, with DANGER on the narrow side and a bigger CAUTION on the wide one; the conveyor's dark
housing on the roof and its orange rail through under it; a white box waiting on the conveyor
outside to the left. The platform runs right up to the booth, and the hall and everything
standing in it (cart, cartons, cabinet, drum, benches, frames) are drawn at the booth's size.
The view the picture starts in is the model's: from behind the arm, a little to its right.

**With the spray off the panel is plain white**, as it hangs there in the model; the strokes
still to come are drawn on it only while it sprays. The words under the picture read as the
model's do: "Painting side 1 of 4 · front".

**One thing is not as in the model, and cannot be.** There the cobot stands on a tall column,
and the panel reaches down past its foot. An SO-101 paints from 8 cm above its own foot to 29,
no lower. So for the panel to fill the doorway down to the booth's floor, the floor is about
level with the arm's foot, and the arm stands on a low plate and collar instead of a column.
(With the column, the whole booth would have had to stand on a block as tall again.)

**Fixed in the picture:** a dotted dark line right across it now and then, out of whichever
block of the arm lay edge on to the camera (a face with no thickness left is now drawn as the
line it looks like); slats of a filter panel showing through the wall it is on from behind;
the spray's cone and arrow drawn over the back of the panel when looking from behind it.

What the motors are sent is as in beta.25 / beta.27, and the loop itself has still only been
run on the simulated arm: the first time on a real one, nothing hung in front and a finger on
Space.

## 1.0.0-beta.37 — 2026-12-09 — The object turns, not the arm

**The spray loop is a new loop.** Until now the arm painted the front and then went round to
the object's left and right. Now it never leaves the front: the object is the one that turns.

**The object is a board** hung in front of the arm, as in the team's model: 9 cm wide, 18 cm tall
and 1.2 cm thick unless you set it otherwise (Spray tab, **Object**: Width, Height, Thickness).
The program hangs it where this arm can paint all four of its faces and says in the log how far
out and how high that is.

**The loop.** From rest: the front; the arm stands clear and waits while the object turns a
quarter of the way round; the left side; a turn; the back; a turn; the right side; and a last
quarter turn that brings the front round again; then rest. Every face is painted straight in
front of the arm, the tool level and 6 cm off it. **While the object turns the arm does not
move**: it has drawn back to where the object's corners cannot reach it.

**No paint wasted on the thin sides.** The front and the back get the strokes across and then as
many up and down, as before. A side of a board is a narrow strip: strokes across it would be
nearly all turn, out in the air. So a narrow face (under 3 cm) gets no strokes across at all, and
only as many up and down as its width calls for at the spacing of the front's: two, on a 1.2 cm
edge. A side takes about 8 seconds where the front takes 34.

**Turning it.** *Turned: By itself* gives a quarter turn a set time (**A turn takes**, 3 s
unless changed) and the arm waits that long. *Turned: By hand* makes the arm wait, however long,
until you press **Turn object**. **Turns** says which way round it goes, seen from above
(clockwise unless changed: the front swings to the arm's left and the object's own left side
comes round first). Note what this is and is not: the program has no motor of its own for the
object. It holds the arm clear for the turn and turns the object in the picture; the object
itself is turned by you, or by a turntable that keeps the same time.

**Turn object** (under the picture, and in the picture's own window): with the spray off it turns
the object in the picture a quarter at a time, so you can look at each face and the strokes it
will get; with the spray waiting for a turn by hand, it tells the arm the object has been turned.

**The picture.** The board hangs from the conveyor in the booth's doorway on a swivel and turns
as the loop turns it; the paint stays on each face as it was laid; the door is tall, as the
board is; the next board waits on the conveyor outside. The words under it say which face is
being painted, when the object is turning, and when the arm is waiting for you to turn it. The
camera starts nearer.

**Changed with it.** *Size* (Half, ¾, Full) is gone: the object's own measurements say how big
the painted area is. *Base from* and *Base to* are one setting, **Base faces**: which way the
base points when the arm is square to the object (an arm set up before keeps facing the way it
did: half way between its two old angles). The switch for an arm whose base counts the other way
now reads "It starts at the top right, not the top left". Measured has a row for each of the four
faces.

**What is the same.** The stop holds the spray where it is and Enter carries it on, in the
middle of a turn too (the turn goes on from where it was held). A motor that lets go or a lost
board makes the spray wait and take up again at the pass it was on. What the motors are sent is
as in beta.25 / beta.27. **This loop has only been run on the simulated arm**: the first time on
a real one, run it with nothing hung in front and a finger on Space.

## 1.0.0-beta.36 — 2026-12-09 — The team's cell, with the arm as it was

What the motors are sent is unchanged (beta.25 / beta.27); this is the Spray picture only.

**The arm is back as it was in beta.33**: grey printed links, dark servo blocks across the
joints, a blue ring on each, the flat jaws, shaded hard. The white cobot of beta.34/35 is gone.
It stands on the cell's pedestal, since the cell's floor is lower than its foot.

**The cell is closer to the team's model.** The orange beam is now what it is there: an overhead
conveyor running right through the booth just under its roof, from one side of the hall to the
other, on black frames either side; the work hangs from it in the doorway, and the next part (a
white box) waits on it outside to the left. The booth has the conveyor's dark housing on its
roof and faint panel seams on its front; the work is a thin panel; benches have blue legs; a
wooden rack with blue rolls stands by the cabinet. The camera starts nearer and more square-on,
as in the model's own view.

**Fixed:** a thin dark line standing up from the pedestal's bolts (the outline of a face a pixel
wide shot out into a spike: such slivers now get no outline); the grid of seams on the booth's
walls (the far-off haze is gentler, and seams are closed with a full line); a conveyor frame
filling the Side view (what the camera is beyond is cut away).

## 1.0.0-beta.35 — 2026-12-09 — The Spray picture made after the team's booth model

What the motors are sent is unchanged (beta.25 / beta.27); this is the Spray picture only.

The cell is now laid out after the team's "Powder arm" model, piece for piece: a hall with a
corrugated grey wall all round, a band of green glass high up, black columns and orange beams; a
concrete floor; the arm, white with grey joint housings, on a white pedestal (steel plate, bolts,
gussets) on a raised concrete platform edged with hazard tape and two white lines; a closed white
booth on a concrete footing with a door towards the arm framed in dark trim and hazard tape on its
threshold, a window in its right side, slatted filter panels inside, a roof with an orange beam
along its edge, and the DANGER (wear respirator while spraying) and CAUTION (robot working, keep
out of zone) signs either side of the door; the work hanging in the doorway from a rail under the
roof; and off to the arm's left a blue cabinet, an orange drum, a cart with two cartons, a
workbench and grey parts hanging from a line. Over it, as in the model: white pills, the cell's
name at the top, what it is doing ("Part 1 · panel · Painting the front · loop 1 · 38%") at the
bottom in the middle with the loop's progress under it, how far the tool is from its mark at the
bottom left. The place tags and the little map are gone. Sizes keep to the arm's own: the booth's
door is as wide and tall as the work the arm paints, so it is wider than the model's.

## 1.0.0-beta.34 — 2026-12-09 — The Spray picture as a spray cell

What the motors are sent is unchanged (beta.25 / beta.27); this is the Spray picture only.

The picture is now a spray cell, in the look of a booth on a shop floor, drawn in a bright, even
light whatever the app's appearance: concrete floor slabs, yellow-and-black hazard tape round the
arm's foot and along the booth's threshold, a white booth sized round the work (its opening
towards the arm, dark inside, slatted filter panels on its back wall, an orange beam over the
opening, DANGER and CAUTION signs either side) and an orange rail across its top that the work
hangs from on a rod. The arm is a white cobot with grey joint housings and dark caps, on a steel
plate. Every solid face (booth, arm, work, paint) is laid down far to near in one pass, so what is
nearer always covers what is further; the paint and the roads are sorted with the face they lie
on, so they never show through it nor stripe it. A wall the camera is outside of is cut away (the
back wall from the Facing view, a side wall from the Side view, the beam and rail from right
above), so the work is always in sight. Tags over the picture are dark with white words; the one
being painted is green.

## 1.0.0-beta.33 — 2026-12-04 — The work where the spray lands, and a picture that glides

What the motors are sent is unchanged (beta.25 / beta.27); this is the Spray picture only.

**The work is where it really is, and only as big as what is painted.** The tool is held level
and points straight out from the base (the arm has no wrist yaw), so each point of its path paints
the point straight out beyond it. The piece being painted is now drawn there: 6 cm beyond the
tool's path, as a small nozzle is held off its work, only as wide as the three places and as tall
as the painted strokes (2 cm of margin), 3.5 cm thick, standing on a post and foot as a part does
on a spray booth's stand. Before, it was a tall oval wall from the table up, almost touching the
tool. The spray cone, the patch where it lands, the paint and the roads are all worked out on that
face; a piece of the arm is hidden only when the work truly stands between it and the camera. The
camera starts further back, so the arm and the work both fit with room round them.

**Smooth.** The arm, the mark and the paint are drawn as they were 25 ms ago, found between the
two real samples either side of that moment, instead of being run on past the last sample and
pulled back when the next one disagreed. Uneven samples or frames no longer show as a twitch.
The arm and the mark still keep pace 1:1, and the paint and the tool's path follow the tool as
drawn rather than running ahead of it.

## 1.0.0-beta.32 — 2026-12-04 — A cleaner window, and a Spray picture you can trust

What the motors are sent is exactly as in beta.25 and beta.27; this release changes only what is
on the screen.

**The window.** The top bar is two calm rows that never overlap at any text size: who and where on
the left, Help, Rest and STOP on the right; then Drive, Speed, the Dance and Spray switches (each
saying in a word whether it is on: Dance / Dancing, Spray / Spraying) and a View menu that holds
text size, dark or light, and full screen. The loop rate moved to the status bar. The joint cards
share the width and all six fit without scrolling, even with the largest text. The side panel's
tabs fill its width; the Spray tab's settings are grouped (Pattern, Base and hand, If it goes the
wrong way, Smoothness, Measured) with every control starting on the same line; the long notes are
folded into "How the spray works". The log keeps its times in a column of their own. Flatter
surfaces, one hairline border, a quieter palette.

**The Spray picture.** The thing is a solid, softly lit part with only its outline drawn; the
floor is ruled every 10 cm and fades. The paint is one colour, laid as a painter lays it: each
stroke a band twice as wide as the strokes are apart, the bands joined into one even coat with a
soft rim, deeper where the strokes up and down have gone over the strokes across. No more grid of
seams. The roads are drawn quietly on the skin where their paint lands, and while it sprays only
what is still to come of the road being run. The places are named in small tags that keep clear
of each other and of the controls. The views are one segmented bar with a button beside it that
opens the picture in its own window. How the loop is going, where the tool is and how far it is
from its mark (green, yellow, red) are in one panel at the bottom left; the little map from above
is in the big window. "Show the tool's path" is a switch under the picture.

Since beta.27, in the betas between: the arm is drawn as solid links and servo blocks, each
piece sorted in depth against the thing; a faint second arm shows the pose asked for when the
real one lags; the spray's landing patch stretches where it strikes at a slant; the tool's path
is drawn only from real readings, cut where the tool travels between roads, smoothed to the
width of a servo count and coloured by how true it ran.

## 1.0.0-beta.27 — 2026-12-03 — Fix: beta.26 all but stopped the arm

**What went wrong.** beta.26 read each servo's Phase byte (register 18) and, going by one
secondary source, took bit 2 to mean "goal speed is counted in fifties" and bit 3 to mean "a goal
speed of 0 means stand still". Every servo of the SO-101 it was run on has both bits set, as it
came. So beta.26 sent its goal speeds divided by fifty, and in place of 0 ("as fast as you can") a
speed of 60. The servos took both in counts a second, as every version before had sent them, and
crawled at a few degrees a second: the arm hardly moved, every joint was reported as not moving,
the spray said the joints could not get to their places, and Rest left joints far short. The
simulated servo had been made to read the bits the same wrong way, so the tests agreed with the
mistake. Found from the log of the run on the arm.

**Fixed.**
* Goal speeds go out exactly as in beta.25: 0 for as fast as it can, and on a stroke the joint's
  own speed in counts a second, whatever the Phase byte holds. The Phase byte is only read, and
  shown in the hardware report. The simulated servo now comes with bits 2 and 3 set like the real
  ones and takes goal speed in counts a second regardless; a test drives it, keys and a whole spray
  loop, and checks what is sent.
* Register 81 is no longer written unless Fast response is on. With it off, 85 gets 254 as every
  version has written, and 81 is left as the servo has it (or put back to what it had, if Fast
  response changed it).
* Protect the gripper is off as it comes (saved under a new name, so beta.26's "on" is not carried
  over). On the arm, beta.26 had not yet written it into any servo: each was holding, and it waits
  until a servo is let go.

Kept from beta.26: the measured numbers, learning from each loop, session recording, the tool speed
ceiling on moves the arm makes by itself, the STOP note, the calibration checks and the LeRobot
export, and Fast response as an option that is off.

Not from beta.26, and worth knowing: the same log, and the one from beta.25 before it, shows the
servos' supply falling to between 3.5 and 4.4 V while they work. That makes every joint weaker and
slower whatever the program does. The supply that came with the arm, plugged straight into the
board, should hold 5 V (or 12 V for 12 V servos).

## 1.0.0-beta.26 — 2026-12-03 — From the research: faster servos, numbers, learning, recording

What the research report *Servoctl improvement opportunities* put first, in its order.

* **Fast response (Setup → Servo tuning, experimental, off as it comes).** The STS3215 has two
  registers that are not in Feetech's published table (85 and 81) and that hold back how quickly a
  servo starts after a goal. Others measured a dead time of 63 to 84 ms as shipped, and 18 to 27 ms
  with them turned off. This switch turns them off and streams every goal with acceleration 0 (85
  only stays off while 41 is 0). They live in RAM and go back to factory values whenever a servo
  loses power, so they are now set on connecting, whenever a servo is held again, and checked one
  servo every three seconds. Off, they are set as before (LeRobot's 254 in 85, the factory 20 in 81).
* **Goal speed in the servo's own units.** (Wrong, and the cause of beta.26 all but stopping the
  arm: see beta.27.) Each servo's Phase byte (18) was read on connecting and goal speeds were sent
  in fifties for bit 2, and never 0 for bit 3.
* **USB latency.** On Linux the FTDI latency timer (16 ms as it comes, longer than a tick) is read on
  connecting and in the hardware report, and **Fix access** now sets it to 1 ms in its udev rule.
* **Measured.** While it sprays, how far the tool is from its mark (average and worst, millimetres,
  by the arm's model from what the servos read) and how many times a joint stepped back when it
  should have been going on, per place, for this loop and the last, on the Spray tab; and a line in
  the log at the end of every loop.
* **Each loop learns from the one before** (iterative learning control, on as it comes). Along each
  road, every 4 mm, the error of each joint is written down; after the road, half of it is added to
  what is asked there the next time, smoothed along the road and kept within 5°. Where a joint was at
  the end of what it can do, nothing is learnt and what was learnt is halved; a road that came out
  worse halves what it had learnt. On the simulated arm at *Medium*, the third loop: as it comes
  0.8 mm on the average (2.9 at worst) becomes 0.6 (2.1); heavy and set to *Smooth*, 3.2 (9.2)
  becomes 1.6 (5.0). At *Fast* on that weak arm the average falls (5.3 to 4.6 mm) but the worst spot
  gets a little worse (22 to 25 mm). It is forgotten when the spray is switched off.
* **Record this session** writes every tick to a CSV file in a *sessions* folder, from a thread of
  its own so a slow disk never makes a tick late.
* **Protect the gripper** (on): LeRobot's overload trip (25 %) and protection current (250) for the
  gripper. Not LeRobot's halved torque, which halves its speed too.
* **Moves it makes by itself keep the tool under 0.25 m/s** (to rest, home, back to a pass, to a
  place), worked out from the arm's model. The strokes and the keys are unchanged.
* **STOP says what it is:** a software stop, not an emergency stop.
* **Calibration:** a hand calibration whose reading went round the end of the scale is refused, and
  **Export for LeRobot** writes the calibration in LeRobot's SO-101 format.
* The configuration file was already written safely (to a temporary file, then renamed), and CI
  already built and tested on Windows as well as Linux; both were checked and left as they were.

110 tests. None of it checked on a real arm. The register meanings and values for Fast response are
from other people's measurements (Rhoban's identification work and one biped project), and LeRobot
chose the opposite value for 85: that is why it is a switch, off as it comes, with numbers to judge
it by.

## 1.0.0-beta.25 — 2026-12-02 — Spray: the front and the sides meet edge to edge

* **No gap between the front and the sides.** The last version cured the overlap by putting a
  strip of bare ground between the front and each side, which was wrong: the three places are
  three faces of one thing (its front, its left side, its right side), and faces meet at a
  corner. Now they do. The front runs from 28° round the thing on one side to 28° on the other,
  each side from there to 95°, and there is nothing between them and nothing of one over
  another. A stroke across stops 1.5 cm short of a corner it shares, and its turn takes the tool
  the rest of the way: it touches the corner and does not cross it. At the two outer ends of
  the path it is as it was. A test holds both halves of that at all three speeds: no point of
  any road is over the line, and each road comes right up to it.
* **The picture shows it as one thing with corners.** The paint of each place is laid right up
  to its corner and stops there, so the three patches lie side by side. An upright line down
  the mesh marks each of the two corners, and the places are named *front*, *1 left side* and
  *2 right side*. The sides lie along the same sweep as the front, not round the flanks,
  because this arm cannot turn its tool sideways; that is the arm's limit, and the picture
  shows where the tool really goes.
* **Fixed: a joint could be left standing with its own correction holding it back.** What is
  added to a joint's goal to hold it up against a load (since beta.22) was only ever changed
  while the joint was close to its mark. If it had been wound one way and the joint then fell
  far behind the other way, it stayed on, and could cancel the whole of what was pulling the
  joint forward: the joint stood still and was reported as blocked. It is now always taken off
  again when the joint is off the other way, and it is capped at 7°, less than the 8° a
  setpoint may lead its joint by, so the two can never cancel. Found by the test with servos
  that take a goal's speed wrongly, when the new layout changed its timing.

A loop takes 161, 113 and 82 seconds at the three speeds, as in the last version. On the
simulated arm at *Medium* the tool is 0.8 mm from its mark on the average and 2.6 at the most
(3.3 and 9.7 on the heavy arm set to *Smooth*). 103 tests. Not checked on a real arm.

## 1.0.0-beta.24 — 2026-12-02 — Spray: the three places no longer overlap

* **Each place keeps to itself.** The front's road ran over the sides, and the sides' over the
  front. It was the turns: to keep the pace even right up to the edge of a patch, a stroke went
  on some 5 cm past it before turning, and 5 cm past the edge of the front is the side. Now
  there is a strip between the front and each side (2.7 cm on an SO-101 with the base swinging
  as it comes), half of it belongs to each neighbour, and a place turns in its own half. No
  point of any place's road, stroke or turn, is over another place; a test holds that at all
  three speeds. The picture shows three patches with clear ground between them, and the bands
  of paint stop at their own edge too.
* **What that costs, and what it gives.** A turn is now about 1.3 cm deep where it was 5, so the
  tool cannot keep its full pace to the very end of a stroke: over the middle half of a stroke
  it is at 99% of its pace, and towards each end it eases down to about half, makes the turn
  and eases up again. Speed is lost and picked up as gradually as before (the same limits on
  every joint), so it is no rougher; it is a different shape. The turns being shorter, a loop is
  shorter: 161, 113 and 82 seconds at the three speeds (they were 170, 122 and 89).
* **Fixed: carrying on from a stop at the very end of a road could take a quarter of a minute.**
  If the stop fell within a millimetre or two of where a road ends, what was left of it was
  planned with its speed rounded away to nothing, and the arm stood for up to 15 s before going
  on. Found by the test that stops the spray at arbitrary moments, when the new layout moved
  one of its stops onto that spot. Fixed in the plan, with a test of its own.

On the simulated arm the tool keeps to its mark as it did (0.8 mm on the average at *Medium*,
2.8 at the most; 3.3 and 12.7 on the heavy arm set to *Smooth*). 103 tests. Not checked on a real
arm.

## 1.0.0-beta.23 — 2026-12-02 — Spray: the stop is a hold; smoother arm, smoother picture

* **STOP holds the spray; it no longer ends it.** `Space` used to end the spray, so the next
  start was from rest, from the first stroke, with the picture wiped. Now the arm stops dead
  where it is (as before: nothing moves while stopped), and the spray is *on hold*: its switch
  stays ON, the status line says *on hold*, the picture keeps what was sprayed and the ring
  stands where the tool stopped. `Enter` or **Resume** carries it on from that very spot, in the
  middle of a stroke if that is where it was, starting gently from a stand. Stopped while the
  gripper moves or on the way to a place, that move is made and it goes on. To end it, click its
  switch while stopped; the arm stays where it is. A joint that was being held up against the
  arm's weight keeps that help while stopped, so the arm stands where it was stopped and does
  not sink a little. (A fault is still different: after a motor lets go or the board is lost it
  goes back to where the pass began.)
* **The servos glide between goals.** Each goal used to go out as a bare place, a hundred a
  second, and the servo jumped at each one: a hundred small shoves a second. On a stroke each
  goal now carries the speed its joint is going at (and a quarter more), so the servo runs to it
  at that speed. On the simulated arm the servos' push changes less than half as much (36 a
  second against 91 at *Medium*, counted in shares of all a servo has) and the tool keeps to its
  mark as before. **Glide between goals** on the Spray tab switches it, also while spraying. It
  checks itself: a joint that is far behind while hardly pushing is being held to a speed, and
  after a third of a second of that the program switches gliding off, says so, and sprays on.
* **The plan waits more gently.** When a joint falls behind, the plan slows its clock. It now
  starts at 1.5° and eases over a third of a second (it was 1° and a seventh), so that on an arm
  which hovers around that the pace does not surge. On a weak arm at *Fast* the tool is a little
  further from its mark for it (27 mm at most on the simulated one, where it was 19).
* **The picture moves evenly, by the arm's clock.** The arm is still drawn from the servos and
  nothing else. But readings come a hundred a second and frames come when they come, so the arm
  used to be drawn at whichever reading was newest, sometimes the same one twice and sometimes
  skipping one. Every reading now carries the moment it was taken, and the arm, the green ring,
  the arrow and the cone are all drawn where they are at the moment of the frame, carried on
  from the last reading at the rate of the last step. One clock for all of them.
* **The status line** no longer runs under the version and the buttons on its right when what it
  says is long; the whole of it shows when the pointer rests on it.

101 tests. One of them stops the spray at 30-odd arbitrary moments in one loop and checks that
every stroke is still done exactly once and in order.

Not checked on a real arm. What gliding does depends on the servo's firmware taking a goal speed
as counts a second and running to the goal at it; the older versions of this program that sent
speeds on your arm suggest it does, and the self-check is there in case it does not. If the arm
is rougher with it than without, switch it off and say so.

## 1.0.0-beta.22 — 2026-12-02 — Spray: the arm keeps to its mark

The live picture showed what the arm had been getting away with: it did not do the pattern it
was drawn next to. It ran behind the green ring, and at the two sides, where it reaches furthest,
it hung under its strokes and did less than the pattern. Until now the spray sent each joint
where the plan had it and never looked at where the joint was. Now it looks, a hundred times a
second, and corrects three things.

* **Lateness.** A servo does what it is told a few hundredths of a second late. Each joint is
  now told where the plan has it that much later, so that it is where the plan has it now. How
  late each joint runs is measured while it sprays (from the part of its error that goes with
  its speed), not assumed.
* **Sag.** A servo holds its goal with a push that grows with how far off it is, so under a load
  it stands short. The weight of the arm is such a load, and it is greatest with the arm
  stretched out, which is at the sides. What is left of a joint's error once its lateness is
  taken out is now taken up by moving its goal over, slowly, up to 10°. It is not done to a
  servo that is already pushing with 70% of what it has.
* **A joint that cannot keep up.** If a joint is more than 1° from where it should be all the
  same, the plan's clock runs slower (down to a fifth of its rate at 3°) until it has caught up.
  The tool slows down along its road and stays on it. An arm that keeps up never comes near
  this, and its loops take exactly as long as before.

On the simulated arm at *Medium*, how far the tool is from the point it is asked to be at:

| The arm | Before: average, most | Now: average, most |
|---|---|---|
| As it comes | 4.6 mm, 9.0 mm | 0.8 mm, 2.8 mm |
| Set to *Smooth* | 9.9 mm, 18.5 mm | 2.0 mm, 6.1 mm |
| With weight that pulls harder the further out it reaches | 11.2 mm, 21.7 mm | 1.4 mm, 5.4 mm |
| That, and set to *Smooth* | 22.5 mm, 43.0 mm | 3.4 mm, 12.5 mm |

(Each figure is for the worst of the three places. The last row is the nearest the simulator
comes to a real arm that sags, and it was the worst before: 43 mm low at the sides.) The tool is
also a little nearer its path than it was (1.9 mm at most, from 2.5), and three loops are still
the same to the hundredth of a second. At *Fast* a soft, heavy arm cannot keep up everywhere:
the plan waits for it, the loop takes 96 s where 89 was planned, and the tool is at most 17 mm
off where it was up to 48.

The picture is as it was, except that the number bottom left is now small. 95 tests.

Not checked on a real arm, and three things about a real one that the simulator does not have:
play in the gears, a servo that sticks before it moves, and how old a reading is by the time the
program has it. The corrections are slow and bounded for that reason. If a joint fidgets while
the arm stands at a place, or the tool weaves along a stroke, say so: the gains are four numbers
at the top of `spray.rs`.

## 1.0.0-beta.21 — 2026-12-02 — Spray: a live picture in three dimensions

The two flat drawings at the top of the Spray tab (the path from above, and the patch) are gone.
In their place is one picture of the whole thing in three dimensions, drawn afresh every frame,
that you can take hold of and turn.

* **It is live.** The arm in the picture is not an animation of what the arm should be doing. It
  is drawn from what the servos read on the last turn of the control loop, a hundredth of a
  second ago, by the same model of the SO-101 the spray itself works from. If a joint lags, sags
  or is pushed by hand, the picture shows it. The gripper opens and shuts in it and the hand
  turns with the wrist's roll. While nothing is spraying it shows the arm wherever it stands, so
  it also works as a picture of the arm for jogging.
* **The thing is a mesh.** It stands on a floor ruled in 5 cm squares, as wide and as deep as the
  path the tool takes round it, with the two heights it is painted between marked on it. It is
  worked out from the settings, so changing the swing of the base, the size or the number of
  strokes changes the picture.
* **The strokes, and the way they go.** Every stroke of all three places is drawn thin where the
  tool will go: red across, yellow up and down, with an arrowhead where each ends, and the
  hairpins between them out beyond the edges. A green ring is where the tool is asked to be at
  this moment, with the piece of road just ahead of it in green and an arrowhead the way it is
  going.
* **The spray, and what it has covered.** A cone comes out of the tool the way the tool really
  points, with drops going down it, as far as the skin of the thing. What has been sprayed stays
  on the thing in bands that overlap by half, red then yellow, so you watch a place fill in. A
  second loop goes over the first coat. At the sides the cone does not meet the flank square on,
  because this arm cannot turn its tool sideways: the picture shows that as it is.
* **Numbers.** Bottom left: where the tool's tip is (out, left or right, up) and, while it sprays,
  how many millimetres the tool is from the point it is asked to be at.
* **Turning it.** Drag to turn it, Shift-drag (or the right button) to slide it, the wheel to
  come nearer, double-click to put it back. Five views are one click each: *Corner*, *Behind*,
  *Side*, *Top*, *Facing*. **Bigger** gives the picture a window of its own that can be dragged
  to any size and stays up whichever tab is open.

Inside: the layout of a loop (`spray::layout`) and how the arm is taken to lie
(`spray::geometry_of`) are now plain functions of the settings, used by the control loop and by
the picture alike. The window works the layout out for itself on a thread of its own (it takes
about a sixth of a second); the control loop gives out nothing new but how far along it is
(`Shared.spray_at`), and is never made to wait for the picture. A frame of the picture costs
about half a millisecond to lay out. The motion of the arm is exactly as in beta.20: the same
tests hold to the same figures. 94 tests.

Not checked: any of it against a real arm. On the simulated arm the picture and the servo
readings agree exactly, because they come from the same numbers; whether the picture matches
what your arm does on the table depends on the same things the spray itself depends on (the
calibration, and which way each servo counts).

## 1.0.0-beta.20 — 2026-12-01 — Spray: it moves the way a spray gun is moved

The motion was jagged. This version is about the motion only, and goes by what painters are
taught and painting robots are programmed to do: the gun square to the work and not fanned, the
gun moving before it reaches the work and after it has left it, even passes, then the same again
crosswise.

* **The turns are made off the work.** A stroke used to end at the edge of the patch in a turn
  barely a centimetre across, which the tool had to brake hard for and whip round. Now it goes
  on past the edge, loses its speed out there, moves over to the next stroke while it is slowest
  and comes back picking its speed up: a long hairpin, some 5 cm deep where there is room. Over
  the patch itself the tool goes at one even speed (at the front never under 97% of its pace),
  and the joints change direction out beyond the edge, where any play in them does not show on
  the work.
* **The tool is held level.** It was tipped down for the low strokes and up for the high ones, to
  reach further: a fanned wrist, which is exactly what a painter is told not to do, and it
  looked wrong. The arm now carries a level tool up and down. The patch is as wide as it was and
  nearly as high (strokes from 9.5 cm above the table up to 25.5); the path round the thing is
  flatter for it, 45 cm across and 6 cm deep. With the tool level the base can swing at most
  about 40° either way; −35.5° to 40° is within that.
* **Speed is picked up and lost gradually.** The corners of the speed plan are rounded off far
  more than they were, and the paces are gentler: *Slow* 14 cm a second, *Medium* 25, *Fast* 40,
  with the joints allowed 280, 500 and 1000° a second, a second. A loop at *Medium* takes two
  minutes on the simulated arm (it was 81 s at last version's Medium, which drove the joints
  nearly twice as hard). *Fast* takes a minute and a half and is less smooth.
* Over a loop all four joints work: the base swings through 75°, the shoulder 75°, the elbow
  101°, the wrist 87°.
* On the simulated arm at *Medium*: three loops of 121.35 s each, every joint ending every stroke
  and turn within 0.1° of the loop before, the tool never more than 3 mm off its path at any size
  and speed, never more than 0.6° from level. 90 tests. Not yet seen on the real arm. What a
  path cannot smooth away is the arm itself: slack in the gears and servos that stick at very
  slow speeds. If it is still jagged, *Setup → Servo tuning* is the next thing to try.

## 1.0.0-beta.19 — 2026-12-01 — Spray: a wider area set by the swing of the base, much faster, and not carried so high

* **The swing of the base is set, and the area follows from it.** Two angles on the Spray tab,
  *Base from* and *Base to*, as the base's card shows them: −35.5° and 40° to start with. The
  front is half way between them, and the path round the thing is made as wide as it takes for
  the base to swing that far. On an SO-101 that is a path 44 cm across (it was 32) and 14 cm
  deep, the base turning 38° to either side (it was 29°). Each has a button to take the angle the
  base is at now. Set further apart than any path can take the base, about 48° either way, it is
  given the widest there is. The *Width* setting is gone: this is what it was for.
* **Much faster.** Speed now chooses how hard the arm is driven as well as how fast the tool
  goes: *Slow* 16 cm a second (last version's medium), *Medium* 40, *Fast* 60, with the joints
  allowed to pick up speed at 350, 900 and 1300° a second, a second. A loop at *Medium*, where it
  starts, takes 81 s on the simulated arm; last version's took 150. It is still one movement
  with no stand between strokes, which is what lets it go faster without the starting and
  stopping that shook the arm before.
* **Not carried so high.** The strokes went up to 33 cm above the table with the tool tipped up
  40°: the arm reaching up over what it painted, its wrist bent back. They now go from 9 cm up
  to 28, the tool all but level at the top (10° up), level 24 cm up, and tipped down below that,
  37° at the lowest stroke. The first stroke starts 5 cm lower than it did.
* Over a loop the base now swings through 75° (it was 57), the shoulder 92° (75), the elbow 83°
  (68). The wrist swings through 32° (76): that is the wrist no longer bending back.
* On the simulated arm at *Medium*: three loops of 80.52 s each, every joint ending every stroke
  and turn within 0.1° of the loop before, the tool never more than 2 mm off its path (3 mm at
  any size and speed, *Fast* included). 90 tests. Not yet seen on the real arm at these speeds:
  if it shakes at *Medium*, *Slow* is last version's pace.

## 1.0.0-beta.18 — 2026-12-01 — Spray: steady, one movement, and it takes up again at the pass it was on

* **Steady.** It was too hard on the arm: every stroke started and stopped, and the joints were
  asked to pick up speed at up to 1000° a second, a second. Now no joint is asked for more than
  300, nor to turn faster than 55 to 80° a second, and the tool goes at 10, 16 or 24 cm a second
  (it was 18, 30, 45). If a joint still shakes on your arm, *Setup → Servo tuning → Smooth* is
  the setting for that.
* **One movement.** The tool no longer stops at the end of every stroke. It goes round a small
  turn just beyond the edge of the patch and is on the next stroke already, slowing for the turn
  as much as the turn needs. The whole road over a place is laid out beforehand and a speed
  worked out for every two millimetres of it. It comes to a stand twice in a place: between the
  strokes across and the strokes up and down, and at the end.
* **It takes up again at the pass it was on.** A motor that lets go (even one that is held again
  at once), a servo that stops answering, the board unplugged or its connection lost: the spray
  stays switched on, stands still, says what it is waiting for, and when everything is answering
  and held again it shuts the gripper, goes back to where that pass began, opens the gripper and
  paints on from there. Before, a motor fault was painted straight through and a lost board ended
  the spray. A joint that comes up against something goes on from the next pass, as before.
* **The hand is set by angle.** Three angles on the Spray tab, as the joints' cards show them:
  *Gripper open* (46.0°), *Roll at the left* (70.8°) and *Roll at the right* (−122.9°), each
  with a button to take the angle the joint is at now. At the front the roll is as it rests;
  shut is where the gripper rests. (The switch that turned the twist round is gone with the
  fixed 60° twist.)
* Room is kept at the edges of each place and at the top and bottom for the turns, so the path
  is a little smaller: 32 cm across and 16 cm deep at *Wide* on an SO-101, strokes from 11 cm up
  to 33; the base turns about 18°, 29° or 35° to either side for the three widths.
* A loop takes longer for being gentler: about two and a half minutes at the medium speed
  (149.6 s on the simulated arm; it was 110).
* On the simulated arm: three loops of 149.63 s each, every joint ending every stroke and turn
  within 0.1° of the loop before, the tool never more than 2 mm off its path (3 mm at any size
  and speed). 90 tests. Not yet seen on the real arm.

## 1.0.0-beta.17 — 2026-12-01 — Spray: the base turns further; the gripper and the wrist say what it is doing

* **The base turns further.** The path of the tool round the thing was a circle, and on a circle
  the base turns about 20° to either side whatever is done. It is now an oval, and a new
  **Width** setting says how wide it is for its depth: *Round* (the circle, 20° either way),
  *Wide* (twice as wide as deep, about 30° either way; where it starts) or *Widest* (three times,
  about 37°). At *Wide* on an SO-101 the path is 34 cm across and 17 cm deep, and the base swings
  through 60° in a loop where it swung through 40. Same layout, same picture, stretched sideways.
* **Still at an even pace.** On an oval, equal turns are not equal distances; the tool's place
  along each stroke is worked out by distance, so it goes along as evenly as it did on the circle.
* **The gripper shows that it is spraying.** It is shut on the way to a place, opens before the
  first stroke there, stays open through every stroke, and shuts after the last. So: open at the
  front, shut; open at the left side, shut; open at the right side, shut; and shut at rest.
* **The wrist shows which side.** On the way to the left side the hand twists 60° to the left, on
  the way to the right side 60° to the right; at the front and at rest it is as it rests. A new
  switch, *It twists the hand the wrong way*, turns that round for an arm whose roll servo counts
  the other way. An arm whose gripper or roll is not calibrated sprays without the show.
* **More exactly the same every loop.** While it sprays, the *Hold exactly* trim is no longer
  added to the goals (it had been carrying the trim of the rest pose into the strokes, and into
  the first opening of the gripper), and the joint-by-joint moves are given a quarter of a second
  to settle. Joints now end every leg within 0.1° of the loop before (it was 0.2°).
* On the simulated arm at *Wide*: 148 legs a loop, three loops of 110.37 s each, the tool never
  more than 3 mm off its path at every size and speed, joint swings of 60° (base), 84°
  (shoulder), 86° (elbow) and 86° (wrist). 88 tests. Not yet seen on the real arm.

## 1.0.0-beta.16 — 2026-12-01 — Spray: nearly twice the area, a little faster; a dancer on the Dance switch

* **A wider area.** The layout is the same (the thing in front, the tool going round it: front, 1,
  2). What it covers at each loop went from about 30 cm round by 16 cm high to about 36 cm round
  by 23 cm high: a little under twice the area. The thing it goes round is bigger (the tool
  11.5 cm from its middle on an SO-101, from 9.5) and stands nearer (its middle 34 cm out, from
  35), and it is painted from 10 cm above the table up to 33 (it was 26).
* **How: the tool tips.** Held level, the tool could reach only a narrow band of heights. It is
  now level in the middle (22 cm up), tipped down for the strokes below that and up for the
  strokes above it, about 40° at the lowest and the highest, as a painter aims who cannot move
  his feet. The strokes are still worked out a hundred times a second, and a stroke up or down
  is still a straight upright line of the tool's tip.
* **More of the motors' travel.** Over a loop the base now turns through 40° (it was 31), the
  shoulder 93° (75), the wrist 87° (89) and the elbow 88° (113). The base and the shoulder go
  further, the wrist as far; the elbow less, because the thing stands nearer. The base cannot do
  much more in this layout: going round something in front is done by reaching.
* **A little faster.** The tool goes along a stroke at 18, 30 or 45 cm a second (16, 26, 40), a
  stroke stands 0.05 s at its end (0.06), and a loop takes 100.5 s on the simulated arm (111)
  although every stroke is longer.
* **Strokes are timed by running through them.** Each stroke is gone through from end to end
  before it is run, and lengthened until no joint is asked for more speed than it has or to pick
  up speed harder than it should. The rule before went by the worst spot on the stroke and made
  the long strokes up and down slower than they needed to be; and without a limit on picking up
  speed, the short steps between strokes fell behind once the tool tipped.
* **Dance has a dancer on it.** The switch showed two musical notes; it now shows a little figure
  striking a pose, one arm up and a hand on the hip.
* On the simulated arm: 142 legs a loop, three loops of 100.54 s each, every joint ending every
  leg within 0.2° of the loop before, the tool never more than 3 mm off its path, at every size
  and speed. 87 tests. Not yet seen on the real arm: the first time, run it with nothing in front
  of it. The low strokes now point the tool down at the table from 10 cm above it.
* Some pictures in the guide still show the notes on the Dance switch.

## 1.0.0-beta.15 — 2026-12-01 — Spray: round the thing again, and every stroke faster

* **The layout of beta.13 is back, and stays**: the thing in front of the arm, and the tool going
  round it in three parts, the front, 1 (the left side) and 2 (the right side). The three flat
  patches round the arm that beta.14 put in its place are gone, and so is its picture.
* **Every stroke is faster.** The tool goes along a stroke at 16, 26 or 40 cm a second (beta.14:
  12, 20, 30; beta.13: 4, 7, 11) and starts at 26. A stroke gets up to speed in a fifth of a
  second (it was a quarter), stands 0.06 s at its end (0.08), and the joints may turn a little
  faster on it. With twelve strokes each way a loop takes 111 s on the simulated arm, where
  beta.14 took 200 and beta.13, with eight strokes, 146.
* **Still on its path.** What beta.14 brought is kept: the joints are worked out a hundred times a
  second from the arm's measurements, not joined up from a few points; every stroke and every
  step between strokes is eased in and out; a stroke up or down is a straight upright line with
  the tool level, not the wrist tilting; and a stroke that would ask a joint for more speed than
  it has is given longer. A stroke across follows its part of the circle about the thing.
* **Kept out of the corner where it crawled.** Close in and low down the arm is folded right up,
  and there the shoulder has to race to move the tool a little: a stroke up or down through
  there took up to 3 s. The arm is now kept 7 cm clear of that corner, as it already was of being
  stretched out straight. The thing it goes round comes out a little smaller for it (the tool
  9.5 cm from its middle on an SO-101, not 11.5) and the slowest stroke takes 1.8 s; a stroke
  across takes 0.6 s.
* **Full range** now means the biggest thing this arm can take the tool round, painted as high as
  it reaches all the way round: the program works that out for the arm it is on and says it in
  the log. Size is half, three quarters or all of that.
* On the simulated arm: 142 legs a loop, three loops of 111.08 s each, every joint ending every
  leg within 0.2° of the loop before, the tool never more than 3 mm off its path and 1° from
  level, at every size and speed. 87 tests. Not yet seen on the real arm.

## 1.0.0-beta.14 — 2026-12-01 — Spray: the whole range, straight strokes, twelve each way, faster

* **The whole range.** The three places are now three flat patches round the arm, edge to edge:
  in front, to the left (1), to the right (2). Together they take the base through all the travel
  it has (up to 104° either way; it was about 16°), and each is as wide and as high as the arm
  reaches every corner of with the tool level: on an SO-101 about 37 cm by 20 cm, 27 cm out, from
  10 cm above the table to 30. The program works that out for the arm it is on and says it in the
  log. Size is now half, three quarters or all of that; it starts at all of it.
* **Straight lines, always.** Every stroke across is a straight level line of the tool's tip from
  one edge of the patch to the other; every stroke up or down is a straight upright one, the tool
  held level (it used to be the wrist tilting). The base, the shoulder, the elbow and the wrist
  are worked out together a hundred times a second for it, where before a stroke was joined up
  from 25 points of an arc.
* **Twelve each way** to start with (it was eight); 1 to 16 can be set.
* **Faster.** The tool goes along a stroke at 12, 20 or 30 cm a second (it was 4, 7 or 11) and
  starts at 20. The third of a second it stood at the end of every stroke is down to 0.08 s, and
  the moves between places are quicker. A stroke that would ask a joint for more speed than it
  has is given longer instead of being run badly.
* **Smooth from stroke to stroke.** Every stroke and every step to the next one is eased in and
  eased out, with no jerk at either end; the step itself is a straight line.
* The old picture of a thing with paths round it is gone, and so is the claim: the patches are
  where the arm reaches round itself. Going round the flanks of something in front turned the
  base about 16° either way, which is the opposite of the whole range.
* Tried and left out: asking each servo a little ahead to make up for how far it runs behind. On
  the simulated arm it made the tool straighter in time and worse in line (4.5 mm off against
  2.6), so it is not in.
* On the simulated arm: 142 legs a loop, three loops of 199.95 s each, every joint ending every
  leg within 0.2° of the loop before, the tool never more than 3 mm off its line and 1° from
  level, at every size and speed. 87 tests. Not yet seen on the real arm: clear the space first.
* Because the settings mean something else now, the three of them start from their new defaults
  once; the two "wrong way round" switches are kept.

## 1.0.0-beta.13 — 2026-12-01 — Spray: left first, a crosswise patch, and strokes that curve round the thing

* **1 is the left side, 2 the right**, and the left is done first. (They were the other way round
  on the arm: its base counts up to the right, not to the left as the program had taken it.)
* **The patch is painted twice over, crosswise**: eight strokes across from the top-left, ending
  at the bottom-left, then eight strokes up and down over the same patch, from the bottom-left to
  the bottom-right. Eight each way to start with; 1 to 12 can be set.
* **The strokes curve.** A stroke across now carries the tool along an arc about the thing in
  front: round its near face at the front, out beside it and round its flank at the sides. The
  base, the shoulder, the elbow and the wrist move together for it. To do that the program now
  has the published measurements of the SO-101 in it and works out every joint's place at every
  point of every stroke. A stroke up or down is still the wrist alone.
* **Which way the servos count** is no longer guessed: the shoulder and the elbow are read off
  the rest pose (the ends of their travel the arm rests at), and two switches on the Spray tab
  turn the base, or the shoulder, elbow and wrist, round for an arm built the other way.
* Size is now the size of the thing (about 16, 20 or 24 cm across); Speed is the speed of the tool
  along a stroke (4, 7 or 11 cm a second). The stations you could pose by hand are gone: the
  places are worked out.
* Still true, and said in the guide: the tool always points straight out from the base, so its
  path goes round the thing but its aim cannot turn in towards the flank.
* On the simulated arm: 94 legs a loop, three loops of 146.03 s each, every joint ending every leg
  within 0.4° of the loop before, the tool never more than 3 mm off its arc. 85 tests. Not yet
  seen on the real arm; the first time, run it with nothing in front of it.

## 1.0.0-beta.12 — 2026-12-01 — Spray, done over: from rest, the front and round each side, every loop the same

* **Nothing to set up.** Spray no longer has to be shown an area. Switch it on and the arm goes to
  rest, rises to face the way it rests, paints the front, comes round fifty degrees to one side and
  paints, round to the other and paints, and goes back to rest. Then again, until it is switched
  off or the loops asked for are done.
* **Steady.** A stroke is the base alone; a row is the wrist alone; the shoulder and the elbow
  stand still for the whole patch; every move starts and stops on a ramp a fifth as hard as usual.
* **Every loop the same.** One loop is a fixed list of legs in a fixed order. Each leg gets the
  time its move takes plus 0.35 s, to the tick, and the next is not asked for until the joints are
  within four degrees of where the leg sent them. Each loop starts and ends at rest. On the
  simulated arm three loops took 41.97 s each, and every joint ended every leg within a tenth of a
  degree of where it had the loop before.
* **Settings**: passes at each place, the size of the patch, the speed of a stroke, the number of
  loops. The tab draws the three places from above (the one it is at lit) and the strokes.
* **Your own stations**: any of the three places can be replaced by a pose you show the arm, for
  reaching further round the thing or turning the wrist to suit the nozzle.
* Said plainly in the guide: the arm has no joint that turns the tool sideways, so at the side
  places it sprays what lies round there, not the flanks of the thing in the middle. A nozzle that
  sprays across the gripper, a turntable, or your own stations are the ways to get at those.
* The two-corner area of beta.11 is gone; a settings file that has one simply loses it.
* 84 tests, on the simulated servo. Not yet seen on the real arm.

## 1.0.0-beta.11 — 2026-12-01 — Spray mode, and switches shown by pictures

* **Spray**, a new mode beside the dance. The arm paints an area in front of it, always in the
  same pattern: from the top-left corner across to the right, a step down, back across to the
  left, a step down, and so on to the bottom (four passes to start with, ending at the bottom-left).
* **The area is shown, not typed in**: on the new **Spray** tab, bring the tool to the top-left
  corner and click, bring it to the bottom-right corner and click. The corners are kept between
  runs. The tab draws the pattern as it will be painted and says which pass it is on.
* **Passes** (1 to 12), **Speed** (slow, medium, fast) and **Coats** (until switched off, or 1, 2
  or 3 and then to rest by itself) are set on the same tab.
* It needs no measurements of the arm: a pass is the base turning between where it stood at the two
  corners, a step down is the other joints going from where they stood at the top towards where
  they stood at the bottom. The tool therefore travels on an arc about the base, facing outwards.
* It is a latch like the dance: keys ignored, window not needed, a failed motor held again and the
  spraying going on. It ends on its switch, on Rest, on Space, or when its coats are done. Dance
  and Spray take the arm from each other; only one is ever on.
* **The Dance and Spray switches are shown by pictures instead of names**: two notes and a spray
  can, each with its switch and ON or OFF. Holding the pointer over one says what it is.
* 83 tests, on the simulated servo. Not yet seen on the real arm.

## 1.0.0-beta.10 — 2026-11-25 — every joint to its ends, the gripper too; a dance for testing the arm

* **Every joint goes to both ends of its travel in every dance.** Each dance has one new long move
  that takes all six joints from end to end of their calibrated travel, to within a tenth of each
  end: the big stretch (Hip-hop), wall to wall (Disco), grand sweep (Waltz), range check (Robot),
  full extension (Salsa). Before, no joint went more than 55° from the middle of its travel.
* **The gripper dances.** It opens and shuts all the way in most moves (it used to move 18 to 26°)
  and is on the move for more than half of every dance.
* **Full range**, a sixth choice in the Dance box, for testing the arm: slow and wide, every joint
  to within four degrees of each end and held there a moment, in four moves (side to side, up and
  over, open and shut, everything at once), 55 seconds a lap.
* The wide moves are written in shares of each joint's own travel, not in degrees, so they fit
  whatever travel the arm was calibrated with; a joint with so much travel that going all the way
  in time would ask too much speed goes as far as its speed allows.
* **A joint that meets something on the way is not left pushing.** After 0.4 s of getting nowhere
  it is named on the status line with the angle it stopped at, backed off three degrees, and not
  sent past that point again while that dance is on. Switching the dance off and on, or choosing
  another, gives it the whole way again. (Before, it kept being sent into whatever was there.)
* The shoulder and the elbow are sent to their ends a quarter of a cycle apart: when one is at an
  end the other is in the middle of its travel.
* The Dance box shows all six choices without scrolling.
* On the simulated servo on 5 V every joint reaches 84 to 93 % of the way to each end in the five
  dances and 91 to 98 % in Full range (the rest is the four degrees kept clear), and stays within
  5° of where it is asked to be for more than 99 % of the time. 80 tests. Not yet seen on the real
  arm, where the table and the arm itself may be in the way of an end that was measured with the
  rest of the arm at rest.

## 1.0.0-beta.9 — 2026-11-25 — the dance does not switch itself off

The dance used to end by itself, and send the arm to rest, when a joint lagged or met something,
when a servo reached 60 °C, when a servo missed three replies or cut out, when a move key was
pressed, and when the window lost sight of the arm. None of that switches it off any more. While
the latch is ON it stays on; only the latch, Rest and Space end it.

* **A motor that cuts out** is held again and eased back into the dance from where it stands (at
  90 °/s at most), while the others keep dancing.
* **A motor that stops answering** drops out, the others dance on, and it walks back in when it
  answers again, held again first if it lost its power.
* **A motor that cuts out three times in a minute** is given a minute off and then tried again,
  for as long as the dance is on. (Outside the dance it is still left free until you hold it.)
* **Heat** no longer ends the dance: at 60 °C the whole dance is danced at half size until every
  servo is below 55 °C.
* **A joint that cannot get where it is sent** is said on the status line, and the dance goes on.
* **A lost board** (USB out) leaves the latch ON, the Dance box says *waiting for the board*, and
  the dance goes on, facing the way it was, as soon as the board is back.
* **Move keys, Home and L are ignored** while it dances, so a brushed key cannot end it.
* **The window** can be hidden, minimised or busy: the dance no longer depends on it.
* Outside the dance the rule of beta.6 is unchanged: whatever goes wrong with a motor, the arm
  ends at rest.
* Worth knowing: a dancing arm now keeps trying whatever happens. If something is really wrong it
  will not give up by itself; switch the latch off or press Space.
* 78 tests, on the simulated servo. Not yet seen on the real arm.

## 1.0.0-beta.8 — 2026-11-25 — longer dances, and a Dance latch that says ON or OFF

* **Dance is a latch that shows its state.** Off: grey, knob on the left, the word OFF. On: green,
  knob on the right, the word ON. One click switches it on and the arm dances at once, round and
  round, for as long as the latch is on; one more click switches it off and the arm goes back to
  rest. (Before, the first click opened a sheet to choose a dance from, so the button did not
  behave like a switch; that sheet is gone.)
* **The dance is chosen in the Dance box** in the second row, before or while dancing. While the
  arm dances the box also shows the move that is playing.
* **The latch follows the arm.** If anything else ends the dance (a fault, a move key, the window
  hidden) it goes back to OFF as the arm goes to rest.
* **Every dance is a dozen moves long**, 52 to 100 seconds a lap on 5 V (they were five or six
  moves and about half a minute), and nine or ten of the twelve belong to that dance alone. New:
  Hip-hop tutting, the nod, scratch, rock and pop (a combo), wind up, the freeze; Disco the bus
  stop, the lasso, funky chicken, the bump, the reach, mirror ball; Waltz the whisk, hesitation,
  the spiral, promenade, pivot, curtsy; Robot boot up, the crank, the robot walk, assembly line,
  typewriter, the mannequin; Salsa side step, the cha, arm styling, suzy q, the spin, the dip.
* Same budgets per joint as before, checked by test for every move and every change of move; on
  the simulated servo on 5 V the joints are within 5° of where they are asked to be for more than
  99 % of the time in all five dances. Not yet seen on the real arm.

## 1.0.0-beta.7 — 2026-11-25 — five dances that are really different, facing the way it stands

* **Every dance has moves of its own.** Three that no other dance has, mixed with a few from a
  shared pool (bounce, body wave, big swing, strike a pose), and no two dances open the same way.
  Hip-hop: pop and drop, the rock, chest pop. Disco: the point, roll the wrist, the hustle. Waltz:
  box step, the turn, rise and fall, the bow. Robot: tick tock, the scan, glitch, power down. Salsa:
  basic step, shimmy, cross-body turn. Before, every dance was the same kind of gentle swaying
  around the same pose, so on the arm they looked alike.
* **It dances facing the way it stands.** The base now dances around wherever it is turned when
  Dance is clicked, instead of first walking to the middle of its travel. At the very end of its
  travel it is turned in just far enough to have room, and says by how much. A dance chosen while
  another is playing keeps the same facing.
* **Explosive again, in balance.** Two new ways for a joint to move besides swaying and hitting:
  the *lock* (across in a snap, then held: pop and lock) and the *pump* (out and back, then a
  pause: a punch, a clap). Speeds are up from about 100 °/s to 150–160 °/s on the wrist, its roll
  and the gripper, 130 on the base, 105 and 120 on the shoulder and the elbow, which make their big
  moves against each other so the weight of the hand stays near the base. No joint goes more than
  55° from its middle (45° before, 60° in beta.4).
* **All six joints in every move.** The Robot no longer moves one joint at a time.
* Every dance is held to a budget per joint, in speed and in how hard it changes speed, by a test.
  On the simulated servo on 5 V the joints are within 5° of where they are asked to be for more
  than 99 % of the time in all five. Not yet seen on the real arm.

## 1.0.0-beta.6 — 2026-11-25 — whatever goes wrong, the arm ends at rest

One rule, applied everywhere: when a motor fails, whatever the arm was doing is over and every joint
that is being held goes back to its rest pose, together, at an unhurried 60 °/s.

* **A motor cuts out** (power dip, overload protection): it is held again, and now the whole arm
  goes to rest. Before, it was held where it stopped and the arm stayed in that pose.
* **A motor stops answering**: the others go to rest at once; it follows as soon as it answers again,
  whether or not it lost its power meanwhile. Before, nothing happened outside a dance.
* **A motor left free to cool, or after three cut-outs in a minute**: the others go to rest; it
  follows when it is held again.
* **The board stops answering** while the arm is held: the arm goes to rest as soon as the board is
  back. Before, it stayed in whatever pose it was caught in.
* **The leader arm is lost**: the follower goes to rest. Before, it held its pose.
* **The dance always ends at rest**: switched off, a move key (the key keeps its joint), a blocked
  joint, a hot servo, a failed motor, the window hidden or frozen. Before, a key or a hidden window
  left it standing mid-move.
* **A self-calibration cut short** by the window going away is not left half way either.
* What it deliberately does not do: move an arm stopped with Space (then or after the stop is
  cleared), power up a joint that was left free, or pretend it can move a motor that has no power or
  does not answer.
* Fixed on the way: a servo that came back after losing its power was shown as held while it was
  not. It is now held again like any that cut out.
* 74 tests, on the simulated servo. Not yet seen on the real arm.

## 1.0.0-beta.5 — 2026-11-25 — five dances to choose from, gentler, round and round

* **Five dances**: Hip-hop, Disco, Waltz, Robot and Salsa. Each has its own set of moves and its
  own tempo (90, 110, 86, 100 and 115 beats a minute).
* **Choosing one**: clicking **Dance** opens a sheet with the five; one click on a dance starts it.
  A **Dance** box in the second row of the toolbar holds the choice, and changing it while the arm
  is dancing changes the dance on the spot: the new one takes over from wherever the arm is, without
  a stop. The choice is remembered between runs.
* **Gentler.** The last show swung up to 60° either side at up to 160 °/s. Now no joint is asked for
  more than about 100 °/s, nor taken more than 45° from its middle, and the hardest change of speed
  anywhere is about a third of what it was. The walk to the middle is slower (60 °/s) and the moves
  swell up over two seconds.
* **Looped.** Every dance goes round and round until it is switched off; its last move fades into
  its first. Switched off, it goes back to rest from whatever it was doing, as before.
* The green button shows the dance and the move: *Dancing · Waltz · rise and fall*.
* Tested, for each of the five, on the simulated servo on 5 V: more than two laps in the right
  order, every joint inside its travel and within 5° of where it is asked to be for over 99 % of the
  time, nothing faster than 135 °/s, then back to rest and holding still. Not yet seen on the real
  arm.

## 1.0.0-beta.4 — 2026-11-25 — the dance is a switch, and it really dances

* **Dance** is a switch: on, the arm dances until it is switched off; off, it goes straight back to
  its rest pose from whatever it was doing. (Before, it ran a 21-second routine once and stopped.)
* A new show: bounce, swing, hit it, strike a pose, wave, shimmy, twist and clap, pump. Every joint
  moves the whole time, up to 60° either side of the middle of its travel.
* It is one continuous motion, not a list of poses: each move gives every joint a sway or a hit, the
  pose at any instant is their sum, and one move cross-fades into the next. No joint stops to wait
  for another. A new drive (`Follow`) keeps each setpoint on that moving path.
* It is sized for the supply: no joint is asked for more than about 150 °/s at 100 beats a minute on
  5 V; on a fuller supply it plays at 120.
* A joint that comes up against something, or a servo at 60 °C, ends the dance and sends the arm
  back to rest. Space still stops it dead where it is.

## 1.0.0-beta.3 — 2026-11-24 — the dot starts dead centre; joints mounted off-centre

* Calibration bars are drawn from where each joint started: the dot begins dead centre on a middle
  mark, and the bar grows left and right from there. (Before, the dot sat wherever the servo's raw
  encoder happened to be, which looked like the joints were already off to one side.)
* The self-calibration sheet shows the same bars while it runs: every joint starts in the middle,
  the one being measured goes one way, back to the middle, and the other way.
* A joint whose travel runs past the end of its encoder's count (a horn mounted off-centre) can now
  be calibrated by hand: it is counted straight through, and the servo is asked whether its firmware
  carries a shifted reading round the turn. If it does, the joint is calibrated like any other; if it
  does not, that is said plainly and nothing is stored.
* By itself, the arm no longer stores a shortened travel for a joint that ran to the end of its
  encoder's count without meeting its own end: that joint is handed over to be done by hand.

## 1.0.0-beta.2 — 2026-11-24 — rest is 0° until calibrated, then 0° is the dead centre

* Before a joint is calibrated, 0° is where it rests. The first time the program meets an arm, the
  pose it finds it in is taken as rest, and every card reads 0.0° there. (Before, an uncalibrated
  joint read whatever its encoder happened to say.) **Use this pose** moves that zero with the rest.
* Once a joint is calibrated, 0° is the dead centre of its travel, and its rest pose keeps its place.
  Calibrating by hand now keeps the rest pose too (before, only the automatic way did).
* **Home** (hold 0) takes every joint to its 0°: the dead centre once calibrated, rest until then.
  **Rest** (End) always goes to where the arm rests.

## 1.0.0-beta.1 — 2026-11-24 — the engine rebuilt around how servos really behave

Versions up to 0.5.1 were developed against a simulated servo that followed its goal perfectly. A
real one lags, sags, saturates and stalls, and on the arm the program was slow to start, ran on when
let go, stood in the wrong place, and its self-calibration failed. This release replaces the motion
engine, the calibration and the simulation they were built on. It is a beta because it has still not
been run on the arm it is for; the Hardware report exists to close that gap.

**Motion**
* The path of every joint is planned in the program and streamed to the servos a hundred times a
  second (acceleration 254, no goal speed: LeRobot's proven setting). Nothing depends on the servo's
  own speed and acceleration planner any more.
* A setpoint is never more than 8° ahead of its joint. A joint that cannot keep up (heavy, blocked,
  or asked for more than a 5 V supply gives) does not run on when it is let go, and a blocked joint is
  noticed and named.
* A key is on the wire before the next tick. Stopping uses a brisker ramp than starting.
* Hold trim is a slow integral on the standing error, within 4°.
* Rest, Home, the dance, nudges and the leader arm all use the same setpoint generator.

**Calibration**
* Measured in the servo's own frame (offset 0), stored with one write that is read back. No frame is
  moved while a joint is being measured, and no reading ever has to be wrapped round the turn by the
  servo (0.5.x relied on that, unverified).
* Automatic: a travel far shorter than a joint of that kind has is not stored; the joint is handed to
  you to do by hand, with one button that lets go of only those joints.
* By hand: one screen, no "middle pose" step; 0° is the middle of the measured travel.
* A joint whose encoder wraps inside its travel (horn mounted half a turn off) is named, not stored
  wrong. A servo that ignores its offset register keeps its zero in the program.
* A reading off the servo's scale (a stale zero) is recognised, shown, and never driven.

**Reliability**
* Addressed reads and writes are retried; settings writes wait for the servo's flash and are read
  back; `Present_Position` is decoded with its sign bit.
* Session log file (`servoctl.log`) beside the settings.
* Hardware report: every register, bus timing, how the servo applies an offset, whether it wraps a
  reading, and a 3° step response per joint, in one text file.
* A servo already holding when the program starts is taken over where it stands.

**Testing**
* A simulated servo with a real position loop: torque that depends on the supply, friction to break
  away from, a no-load speed, gravity, end stops, overload protection, and a frame that is not
  wrapped. 57 tests run against it in simulated time, in under a second, the same every time.

## 0.5.1 — 2026-11-20 — an arm on a 5 V supply is a working arm

* Fixed: a standard SO-101 runs its "7.4 V" servos from a 5 V supply and reads about 5.1 V. The
  program took anything under 6 V for "running off USB", so Self-calibrate and Check & fix refused
  every joint and a warning came up on every connect. The line is now 4.5 V (a supply that really is
  sagging), and the wording no longer says 7.4 V.
* Self-calibration pushes as hard as it would on a fuller supply: 60% at 7.4 V, about 87% at 5.1 V,
  40% on 12 V servos. On 5 V, 60% would not have lifted the arm.

## 0.5.0 — 2026-11-20 — the arm calibrates itself

* Self-calibrate: one button. The arm starts from rest (it goes to the saved rest pose first; with none
  saved, the pose it is in is its rest), then each joint in turn runs slowly to one end, back, to the
  other end, and back to rest. Zero (the middle of the travel), limits (2° inside each end) and the
  rest pose are stored in the servo and in the program. A joint with no ends within half a turn either
  way is set up as free-turning.
* It measures gently: 60% torque, about 45°/s, and an end is "stood still for 0.35 s short of where it
  was sent". A joint whose travel is more than half a turn from rest is still measured in full: the
  servo's frame is moved under it between the two sweeps.
* Space stops it, and so does a window that goes away. Whatever was stored for a joint is always what
  the servo holds, however it ends. It refuses to measure if the arm could not get to rest.
* The report sheet lists every joint with its travel in degrees, or what to do about it.
* The guided by-hand assistant and the single-joint steps are still there, under the button.

## 0.4.0 — 2026-11-20 — faults that fix themselves, calibration anyone can follow

* A servo that cuts out is held again by itself (three times a minute at most, never while hot); a
  tripped protection is reset by itself; settings that stop a servo working are repaired on connecting.
* Check & fix: every joint checked, repaired where software can, its motor tested with a 3° move, and
  given one word — Works, Repaired, or Needs you with what to do.
* Calibration is a guided assistant: what will happen, a picture of the middle pose, each joint named
  for what it does with a bar that grows as you move it, and the arm held again at the end.
* A banner above the cards says when the arm is not calibrated or a joint needs a look, with the one
  button that deals with it. The single-joint steps are tucked under "One joint at a time…".
* Sheets are drawn above the dimming layer.

## 0.3.0 — 2026-11-20 — dance, whole-arm calibration, Rest that never blocks, faster

* Dance: one button, a 21-second routine around where the arm stands, inside its calibrated travel.
* Calibrate whole arm: one button, then two clicks — zero for all joints, limits for all joints.
  Rest then returns to that zero. Setting a zero clears a rest pose saved against the old one.
* Rest never holds anything up: keys work while it runs, it can be clicked again mid-move, and a
  joint that cannot arrive no longer keeps it open. (Before, the keys were dead until every joint was
  within 1° of rest, which a loaded joint never is.)
* Faster: Factory servo gain is the default again (Smooth made the arm answer slowly), speeds are
  30 / 120 / 240 °/s, ramps take 0.10 s, Rest moves at 120 °/s at least, the hold trim is quicker.
* The window redraws at full rate only while something moves.
* Confirmation sheets no longer have an empty gap in the middle.

## 0.2.0 — 2026-11-20 — smooth motion, exact holds, no waiting

* Jog: the servo is given a goal well ahead and the speed to travel at, and its own planner does the
  ramp and the cruise. Before, the goal was kept so close that the servo was always braking.
* Stop: letting go sends the point where the servo's braking ramp ends, so it slows to a halt there.
  Before, it was told to stop a degree ahead, could not, ran past and came back (the bounce).
* Every ramp takes 0.12 s whatever the speed; Home and Rest give each joint its own speed and
  acceleration so all of them start, ramp and arrive together.
* Shift held = a quarter of the speed.
* Servo tuning: Smooth (P 16, LeRobot's SO-101 setting) is the default; Factory and Strong remain.
* Hold exactly: a loaded joint that settles short is trimmed onto its target (switch on Setup tab).
* No waiting: a key press is handled when it arrives (vsync off) and its goal is sent at once
  (the control thread waits on the command channel); servos answer without their 0.5 ms delay.
* The simulated servo now behaves like a real one (ramp, cruise, brake, sag under load).
* A saved tuning choice from any earlier build is replaced by Smooth once.

## 0.1.0 — 2026-11-06 to 2026-11-09 — ten builds under one number

1. First working program: 100 Hz loop, keyboard jog, calibration, leader arm.
2. Release zip with the user guide; first interface pass.
3. Loading screen; speed and compatibility audit.
4. Interface redesign (one design system, two fonts, light and dark).
5. Fixed window or full screen; no overlapping text.
6. Plug and play: finds the board, reconnects, fixes Linux serial permission.
7. Safety pass: stop key after Tab, focus loss, hold on exit, watchdog, torque re-read.
8. Strength profile, rest pose, 300 °/s — bounced on a real arm.
9. Speeds and loop back to what worked; instant readout; stuck-joint diagnosis.
10. Rest as an always-available button (tagged `v0.1.0` in git).

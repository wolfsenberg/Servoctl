# servoctl — what changed, version by version

From 0.2.0 on, every release has its own number, its own zip, and a tag in the source's git history.
The number is shown at the bottom right of the window.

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

# servoctl — User Guide

servoctl is a small program for setting up and driving a robot arm made of Feetech STS servos (for
example the LeRobot SO-101). You plug the arm's servo board into the computer, open servoctl, and:

* **move the arm with the keyboard** (or by holding buttons on the screen),
* **calibrate the arm** — automatically, or by moving each joint by hand,
* **check the hardware** — one button writes down what the servos and the bus really do,
* optionally **move a second "leader" arm by hand and have this arm copy it**.

You do not need to install anything else.

---

## 1. Getting the program

### Windows

1. Open the `windows` folder.
2. Double-click **`servoctl.exe`**.

If Windows shows *"Windows protected your PC"* the first time, click **More info**, then **Run anyway**.
That message appears for any new program that has not paid Microsoft for a signing certificate; it does
not mean the file is unsafe.

Nothing has to be installed first: the program uses only what Windows itself has. It runs on every
Windows 10 and 11, 32-bit and 64-bit. There are two files: `servoctl.exe` runs on any Windows, and on a
64-bit Windows it starts `servoctl-64bit.exe`, which is the same program made for those. Keep the two
together and always start `servoctl.exe`.

If a computer's graphics driver is missing or old, the program draws its window with Direct3D instead
of OpenGL, by itself; the Log says so once. Only if a message says it could not open its window at all
is there something to do: let Windows Update install the graphics driver (the message says where).

**On a stick.** To use the same arm on several computers, make a folder called `servoctl-data`
beside the `windows` and `linux` folders. The program then keeps the arm's calibration, its settings,
its log and its recordings in that folder and not on the computer, so the stick can be plugged into
any Windows or Linux computer and the arm is ready.

### Linux

1. Open the `linux` folder in a terminal.
2. Run `./run.sh` the first time. It makes the file runnable and, with your password, lets your user
   open USB serial ports (a udev rule, so it works at once, and the `dialout` group, so it stays that
   way). Skip this and the program will offer to do the same thing itself with a **Fix access** button.
3. After that, `./servoctl` — or double-click it in the file manager.

It runs on any 64-bit desktop Linux from 2016 on (Ubuntu 16.04, Debian 9, RHEL or CentOS 7 with its
updates, and anything newer), on X11 or Wayland, and needs nothing installed.

### macOS

Not provided in this copy. The program builds on a Mac from the `source` folder with Rust installed
(`cargo build --release`).

---

## 2. First time: connect

When the program opens it shows its loading screen while it looks for the servo board (a second or
two; a **Continue** button appears if a port is slow to answer):

![Loading](docs/img/g5.png)

Then, if no board was found yet, the Connect screen — and it keeps watching:

![Connect screen](docs/img/g0.png)

**It is plug and play.** The order does not matter: open the program first or plug the board in
first. Every few seconds it looks for a USB serial board, pings it for servos, and connects to the one
that answers. The top left says **Connected** in green and the servos appear as cards. Unplug the
board and it says so and waits; plug it back in and it reconnects. Plug a servo into a bare board and
it appears on its own.

1. Plug the servo board into USB. Power the servos with the supply that came with the arm (5 V for
   the standard SO-101, 12 V for the 12 V version). USB alone does not power them.
2. Wait a moment. If nothing happens, the message at the bottom says why — see the next section for
   each message. To pick a port by hand, click the box that says *Find the board automatically*,
   choose it, and click **Connect**; the program then sticks to that port.

**Linux, first time: "Board found, no permission".** Linux lets only members of the `dialout` group
use serial ports. The program says so and offers to fix it:

![No permission](docs/img/g9.png)

Click **Fix access**, type your password in the window that opens, and it connects a second later. (It
installs a one-line rule for the servo boards' USB chips and adds you to `dialout`; nothing else.) If
you would rather do it yourself: `sudo usermod -aG dialout $USER`, then log out and in.

**Windows**: the Waveshare board's CH343 chip gets its driver from Windows Update by itself; if the
board shows in Device Manager with a warning, let Windows search for the driver. *"Access is denied"*
means another program (the Godot bridge, a serial monitor) has the port open — close it, and the
program connects by itself.

The message at the very bottom of the window always shows the last thing that happened. Red means
something went wrong; click **Log** on the right of that line to see everything.

---

## 3. The main screen

![Main screen](docs/img/g1.png)

Prefer a light screen? Click **Light** at the top right; it is remembered.

![Light screen](docs/img/g7.png)

**Top bar, first row**: what is connected, **Help**, and the big red **STOP**.

**Second row**: how the arm is driven (*Keyboard* or *Leader arm*), the **Speed** (Slow / Medium /
Fast), and on the right **Text** size (A− / A+), **Light / Dark**, and **Full screen**. Text size and
colour are remembered.

**Two window sizes.** Windowed is a fixed 1280 × 800 that cannot be dragged larger or smaller, so
everything is always the same size in the same place. **Full screen** (the □ button at the top right, **View → Full screen**, or
F11) uses the whole display: everything is drawn larger to fill it, and more cards stand side by
side. The same button, or F11, puts the window back. A second after it is asked for, the Log says
what came of it (*Full screen: 1920 × 1080*). Started as `servoctl --fullscreen`, the program opens
full screen, for a cell's own screen.

**Nothing is cut off.** A page with more on it than fits shows a thin handle at its right edge and
fades at the edge where there is more: turn the wheel over it, or drag the handle. The line at the
bottom shows the last message; one too long for it is shown as far as whole sentences fit, with
**More in the Log**.

**One card per joint.** Each card shows:

* the joint's name and its servo ID, and the two keys that move it (for example `Q / A`);
* the **angle** in large digits;
* its state, as a word in a capsule: **Holding** (powered, keeps its position), **Free** (unpowered, moves
  by hand), **Moving**, **Stopped**, **Not answering** or **Fault**;
* the load, voltage and temperature of the servo;
* a bar showing where the joint is between its two limits (orange marker = not calibrated yet, green =
  calibrated);
* **−** and **+** buttons (hold them to move), **Hold / Let go**, and **Calibrate**.

Click a card to select it (blue outline). The Calibrate tab works on the selected joint. The reasons
behind the layout and the words are in `DESIGN.md`.

---

## 4. Moving the arm

| Do this | What happens |
|---|---|
| **Hold** `Q` or `A` | Joint 1 moves + or −, for as long as you hold the key |
| `W`/`S`, `E`/`D`, `R`/`F`, `T`/`G`, `Y`/`H` | Joints 2 to 6, the same way. You can hold several keys at once. |
| **Hold** the **−** / **+** button on a card | The same, with the mouse |
| `↑` / `↓` | Move the selected card's joint. `Tab` selects the next card. |
| `1` `2` `3` | Speed: slow (30°/s), medium (120°/s), fast (240°/s) |
| **Hold** `0` or `Home` | Every joint goes to its zero, together |
| `End`, or the **Rest** button | One press: every joint goes to its saved rest pose, together, and holds there |
| `Space` | **STOP**: every servo holds exactly where it is. Nothing moves. |
| `Enter` | Clears the stop. A spray that was on hold carries on from where it was. |
| `F1` or **? Help** | The help window |

A key acts at once: the joint's new goal is on the wire before the program's next tick. When you let
go, the joint slows to a stand in a few degrees (about 1° at slow, 4° at medium, more at fast) and
does not run past and come back. For lining a joint up exactly, **hold Shift**: every move is then a
quarter of the chosen speed. The first time you move a joint its servo powers on (*Free* becomes
*Holding*).

Fast asks for 240°/s. On the standard 5 V supply the servos top out a little under 200°/s; a joint
asked for more simply goes as fast as it can, and still stops cleanly.

When the stop is on, a yellow band says so and the red button becomes **Resume**:

![Stopped](docs/img/g6.png)

**STOP never makes the arm go limp.** A limp arm falls. If you *want* the arm free — to pose it by
hand — use **Let go** on a card, or **Let go of all** on the Setup tab, and support the arm first.

**Closing the program does not make the arm go limp either**: the servos keep holding where they are
until their power is switched off. If you want it limp before closing, **Let go of all** first.

**Letting go of the keyboard always stops the joint**, even when the window loses focus (you click
another program while holding a key) or freezes: the arm stops within a third of a second. **Space
stops the arm whatever is open on screen**, except while you are typing in a text box — press Escape
or click elsewhere first.

**Home takes every joint to its 0°**: the dead centre of its travel once calibrated, where it rests until then.

### Rest pose

The blue **Rest** button at the top (or the `End` key) takes the whole arm back to where it rests,
in one click, every joint arriving together, and holds it there. It moves at 120°/s, or at the chosen
speed if that is faster.

Where is "rest"? The first time the program meets an arm, the pose it finds it in is taken as its
rest (so start it with the arm folded down, the way it sits when it is off). To choose another: put
the arm where you want it, by hand with the joints let go or with the keys, then on the **Setup**
tab, under *Rest pose*, click **Use this pose**.

**What 0° means.** Until a joint is calibrated, 0° is where it rests: every card reads 0.0° with the
arm at rest, and the number is simply how far the joint is from there. Once a joint is calibrated,
0° is the dead centre of its travel, as far from one end as from the other; its rest pose keeps its
place and now reads whatever angle that is (a joint that rests on its end reads about −90°).
So after calibrating there are two places to send the arm: **Rest** (End) goes to where it rests,
**Home** (hold `0`) goes to the dead centre of every joint.

| Not calibrated: the arm at rest reads 0° | Calibrated, after Home: 0° is the dead centre |
|---|---|
| ![At rest, before calibrating](docs/img/g19.png) | ![At the dead centre, after calibrating](docs/img/g20.png) |

**Rest never gets in the way.** The move keys work while the arm is on its way to rest: a joint you
take with a key is yours, the others carry on. Click **Rest** again at any moment, mid-move included.
A joint that cannot get there (something in the way, too heavy) is named on the status line and the
rest of the arm still arrives. **Space** stops it like anything else.

### Dance

![The Dance latch, off](docs/img/g22.png)

**Dance** is a latch: it stays where you put it, and it shows which way it is. It is the switch
with the little dancing figure on it, at the top; the one beside it, with the spray can, is **Spray**
(below). Hold the pointer over either and it says what it is and what a click will do.

| The latch | What it means |
|---|---|
| Grey, knob on the left, **OFF** | The arm is not dancing. |
| Green, knob on the right, **ON** | The arm is dancing, and keeps dancing, round and round. |

* **Click it ON** and the arm rises into its stance, the moves swell up over two seconds, and it
  dances the dance chosen in the **Dance** box below, **for as long as the latch is on**. It never
  stops by itself.
* **Click it again, OFF,** and the arm stops dancing and goes straight back to its rest pose, from
  whatever it was doing, and holds there.

**Nothing switches it off but you.** While the latch is ON the dance stays on: a motor that fails
is put right and joins in again, the move keys are ignored, and the window can be hidden or
minimised. Only three things end it, and all three are yours: the latch itself, **Rest**, and
`Space`.

![The latch on, and the Dance box](docs/img/g21.png)

**Choosing the dance.** The **Dance** box in the second row holds the choice: Hip-hop, Disco, Waltz,
Robot, Salsa, or **Full range** (the one for testing the arm, below). Choose before switching on, or change it while the arm is dancing and the new dance
takes over from wherever the arm is, without stopping first. While it dances the box also shows the
move that is playing, in green. The choice is kept between runs.

![Changing the dance while it dances](docs/img/g23.png)

**It dances facing the way it stands.** Wherever the base is turned when you switch it on, far left,
far right or anywhere between, that is the direction the dance faces: the base swings around that
heading, not around the middle of its travel. Only at the very end of its travel, where there is no
room to swing, it is turned in a little first (the status line says by how much). Changing the dance
while it dances keeps the same facing. The other joints go to the middle of their travel, which is
the stance every dance is written around. (The one move of each dance that takes every joint from
end to end takes the base right round its travel too; it comes back to face the way it did.)

**Every joint goes to both ends of its travel, the gripper too.** Each dance has one long move
(in italics below) that takes all six joints from one end of their calibrated travel to the other,
to within a tenth of each end, and the gripper opens and shuts all the way in most of the other
moves as well: it is on the move for more than half of every dance. Those wide moves are written
in shares of each joint's own travel, so they fit whatever your arm's travel turns out to be.

**Each dance is thirteen moves long,** a minute or more before anything comes round again, and ten
or eleven of them belong to that dance alone (in bold; the rest come from a pool they share):

| Dance | Tempo | A lap | Its moves, in order, then round again |
|---|---|---|---|
| **Hip-hop** | 90 | 80 s | bounce, **pop and drop**, **the rock**, **tutting**, strike a pose, **chest pop**, **the nod**, **scratch**, body wave, **rock and pop**, ***the big stretch***, **wind up**, **the freeze** |
| **Disco** | 110 | 68 s | **the point**, bounce, **roll the wrist**, **the bus stop**, big swing, **the hustle**, **the lasso**, ***wall to wall***, **funky chicken**, strike a pose, **the bump**, **the reach**, **mirror ball** |
| **Waltz** | 86 | 119 s | **box step**, **the whisk**, **the turn**, body wave, **rise and fall**, **hesitation**, **the spiral**, big swing, **promenade**, **pivot**, ***grand sweep***, **curtsy**, **the bow** |
| **Robot** | 100 | 63 s | **boot up**, **tick tock**, **the scan**, strike a pose, **the crank**, **glitch**, **the robot walk**, **assembly line**, bounce, **typewriter**, ***range check***, **the mannequin**, **power down** |
| **Salsa** | 115 | 65 s | **basic step**, **shimmy**, **side step**, bounce, **cross-body turn**, **the cha**, **arm styling**, body wave, **suzy q**, **the spin**, ***full extension***, big swing, **the dip** |
| **Full range** | 80 | 55 s | ***side to side***, ***up and over***, ***open and shut***, ***everything at once*** |

Tempo is in beats a minute on a full supply; the lap times are for a 5 V supply, where every dance
is played about 13 % slower because the servos are.

![Full range: the base and the roll at one end of their travel](docs/img/g24.png)

**Full range: the dance for testing the arm.** Slow and wide, nothing else: every joint is driven
to within four degrees of each end of its travel and held there a moment, first the base and the
hand, then the shoulder and the elbow, then the gripper, the wrist and its roll, then all six
together. Watch the numbers on the cards against the ends printed under each bar: a joint that goes
all the way shows it there. One that does not is named on the status line with the angle it
stopped at.

**When a joint meets something on the way.** Each joint's travel was measured on its own, with the
rest of the arm at rest. In a dance the others are somewhere else, so a joint can meet the table or
the arm itself before the end it was calibrated to. The program does not leave it pushing: after
0.4 s of getting nowhere it says so (*… stopped at 33°, 20° short of where the dance was taking
it*), backs it off three degrees, and for as long as that dance is on does not send it past that
point again. The dance goes on with the room it has. Switching the dance off and on, or choosing
another, gives the joint its whole travel to try again. The shoulder and the elbow are sent to
their ends a quarter of a cycle apart (when one is at an end the other is in the middle of its
travel), to keep the arm from being stretched out flat; but the table is where you put it, so **the first time, watch it and keep a hand on
`Space`.**

| Move | What the arm does |
|---|---|
| *Hip-hop* | |
| pop and drop | The shoulder drops as the elbow opens, every other beat; the wrist and its roll lock in between. |
| the rock | The base locks from side to side every two beats with the arm bouncing on top of it. |
| tutting | Square angles, one joint after another: each snaps to its other corner and stands. |
| chest pop | On every beat the elbow and the wrist punch out against each other. |
| the nod | The wrist nods hard on every beat, the gripper answering on the off beat. |
| scratch | Short and fast, back and forth on the base and the roll, like a hand on a record. |
| rock and pop | A combo: the rock underneath, pop and drop on top of it. |
| wind up | Slow and wide, gathering itself for the next round. |
| the big stretch | Every joint out to one end of its travel and back to the other, the gripper opening and shutting all the way. |
| the freeze | Stopped dead in a crooked pose, only the hand still ticking. |
| *Disco* | |
| the point | The whole arm is thrown up to one side and held, then down across to the other. |
| roll the wrist | The roll and the wrist a quarter apart: the hand draws circles. |
| the bus stop | Two beats one way, two beats the other, the wrist kicking and the gripper clapping in turn. |
| the hustle | Stepping side to side, the elbow pumping and the gripper clapping on the off beat. |
| the lasso | Everything going round together, a quarter apart: the hand circles overhead. |
| funky chicken | The elbow flapping on every beat, the hand locking from side to side. |
| the bump | A bump out to one side and back, the hand thrown the other way. |
| the reach | Stretched right up and brought back down, every other beat. |
| wall to wall | From one end of everything to the other: the whole of every joint's travel, the hand turning right round. |
| mirror ball | The hand turning all the way round and back while the whole arm drifts across. |
| *Waltz* | |
| box step | One bar out, one bar back, the arm rising on the first beat of each. |
| the whisk | A flick of the wrist on the first beat of every bar, the hand turning through it. |
| the turn | All the way round one way and all the way back, the hand turning against it. |
| rise and fall | Up on one, down through two and three. |
| hesitation | A step, and then held through the rest of the bar. |
| the spiral | The hand going round twice for every once of the base: a figure of eight. |
| promenade | Walking it across and back, the hand leading the way. |
| pivot | Twice as quick: a turn on every bar, the arm stepping two to the bar. |
| grand sweep | The widest it can go: every joint from end to end of its travel, two bars each way. |
| curtsy | Drawn back and up, the hand opening once. |
| the bow | Folded forward and held, the hand turned out and open. |
| *Robot* | |
| boot up | Coming upright joint by joint, the gripper testing itself. |
| tick tock | Every joint snaps to the other side and stands, one after another down the arm. |
| the scan | A wide turn in two snaps, the arm and the hand re-aiming in between. |
| the crank | The shoulder and the elbow taking turns to wind, like a ratchet. |
| glitch | A short fit of small fast locks, all over. |
| the robot walk | Left, right, left, right: the shoulder and the elbow swapping sides as the base steps. |
| assembly line | Reach down, grip, lift, turn, put down, and back for the next one. |
| typewriter | The wrist pecking on every beat while the carriage moves across, then back. |
| range check | Every joint driven to one end of its travel, held there a moment, and driven to the other. |
| the mannequin | Stiff as a shop dummy, turned to face the other way. |
| power down | Slumped forward, the hand hanging open, twitching. |
| *Salsa* | |
| basic step | The base stepping side, together, side; the hand turning the other way. |
| shimmy | The hand shaking twice a beat while the arm keeps stepping. |
| side step | Out to one side and held for two beats, then the other, the hand rolling all the while. |
| cross-body turn | Swung right across and back, the elbow tucking in as it passes. |
| the cha | Everything on every beat: the base and the hand shaking against each other. |
| arm styling | Long and loose: the arm opening out and folding in, the hand trailing after it. |
| suzy q | Twisting from side to side, the wrist kicking across on every beat. |
| the spin | The hand spun right round and back, the arm ducking under it. |
| full extension | Stretched out as far as every joint will go, one way and then the other. |
| the dip | Laid right over and held, the hand still playing. |
| *Full range* | |
| side to side | The base and the hand turned from one end to the other and held at each. |
| up and over | The shoulder and the elbow from end to end, a quarter apart. |
| open and shut | The gripper right open and right shut, the wrist and its roll from end to end. |
| everything at once | All six joints from end to end together. |
| *Shared* | |
| bounce, body wave, big swing, strike a pose | On the beat; a wave from the base out to the gripper; the whole arm swung wide; thrown to one side and held. |

**Explosive, and in balance.** Every move uses all six joints at once. The punch is put where it
costs least: the wrist, its roll and the gripper are light, so they get the fast snaps and claps (up
to 150 to 160 °/s); the shoulder and the elbow carry the arm, so they make big moves at a speed
they can afford (105 and 120 °/s at most), usually against each other, one opening as the other
closes, which keeps the weight of the hand near the base instead of throwing it about; and the base,
which swings everything, is never asked for more than 130 °/s. The quick moves stay within 55° of
the middle of each joint's travel; the wide ones go to the ends, slowly enough to stay inside the
same speeds; and every joint stays 4° clear of every end. Each move has a budget per
joint, in speed and in how hard it changes speed, and a test holds every dance to it.

**Smooth.** A dance is one continuous motion, not a list of poses to stop at. A part can sway, hit
(across quicker, a moment's rest at each end), lock (across in a snap, then held) or pump (out and
back, then a pause), and every one of those is a smooth curve; one move fades into the next over a
beat and a half; and all six joints follow together, so no joint waits for another. The last move
of a dance fades into its first, which is why it can go round for as long as you like.

It needs a calibrated arm and **clear space all round and above**.

What ends the dance:

| | |
|---|---|
| The **Dance** latch clicked OFF | Back to rest. |
| **Rest** (or `End`) | Back to rest; the latch goes OFF. |
| `Space` | Stops dead, exactly where it is; the latch goes OFF. A stop that then moved the arm would not be a stop. Click **Rest** afterwards. |

What does **not** end it, and what happens instead:

| While it is dancing | What the program does |
|---|---|
| A motor cuts out (a power dip, its overload protection) | It is held again and eased back into the dance from where it stands. The others never stop. |
| A motor stops answering (its cable, its power) | The others dance on without it. When it answers again it is held again if need be and walks back in. |
| A motor cuts out three times in a minute | It is given a minute off while the others dance on, then tried again, and again after that. |
| A servo reaches 60 °C | The whole dance is made half as big (about half the speed, a quarter of the work) until every servo is below 55 °C, then full size again. One that cuts out at 70 °C rejoins once it has cooled. |
| A joint cannot get where the dance sends it (something in its way, too heavy there) | Said on the status line with the angle it stopped at. It is backed off three degrees and not sent past that point again while this dance is on; the dance goes on. |
| The board stops answering (USB out) | The latch stays ON and the Dance box says *waiting for the board*. The moment the board is back the dance goes on, facing the way it was. |
| A move key, `Home`, `L` | Ignored, with a line saying the arm is dancing. |
| The window hidden, minimised or busy | Nothing: it dances on. |
| You click **Let go** on one joint | That joint is left out, and stays out until you click **Hold** on it. |

This means **a dancing arm keeps trying**. If something is really wrong (a joint jammed against the
table, a servo that keeps tripping) it will not give up by itself: switch the latch off, or press
`Space`.

### Spray

![The Spray tab](docs/img/g25.png)

**Spray** paints what is in front of the arm, then goes round its left side, then its right, and
goes back to rest, and every loop is the same loop. Its switch is the one with the spray can, beside
the dance. There is nothing to set up: put the thing in front of the arm as it rests, and switch
it on.

**The picture at the top of the tab is the arm, live.** It is not a drawing of what should
happen. The arm in it is drawn from what the servos read, a hundred times a second, so what you
see there is where the arm is now: move a joint with its keys, or by hand with it let go, and the
picture moves with it.

* **The thing** is the grey mesh standing on the floor (the squares are 5 cm). It is as wide and as
  deep as the path the tool takes round it, and the two brighter rings on it are the heights the
  strokes go between.
* **The thin lines** are every stroke of the loop: red across, yellow up and down, each with an
  arrowhead where it ends. Over each place is its name: *front*, *1 left side*, *2 right side*.
* **Green** is the present moment: a ring where the tool is asked to be, a short piece of the road
  ahead of it, and an arrowhead the way it is going. The green line on the floor is the way the
  base is turned, between the two thin green lines that are the ends of its swing.
* **The cone** out of the tool is the spray, the way the tool points. **What has been sprayed
  stays on the thing**, red first and yellow over it, so a place fills in as you watch.
* **Bottom left** is where the tip of the tool is, in centimetres, and how far it is from the
  point it is asked to be at.

Drag the picture to turn it. Hold Shift and drag (or use the right button) to slide it. The wheel
brings it nearer. Double-click puts it back. *Corner*, *Behind*, *Side*, *Top* and *Facing* are
views from fixed places, and **Bigger** puts the picture in a window of its own that you can drag
to any size; it stays up while you use the other tabs.

The picture goes by the same model of the arm as the spray does. If the arm on your table and the
arm in the picture do different things (one reaches up where the other reaches down, or goes left
where the other goes right), the two switches under *If your arm does it the wrong way round* are
what to try.

**One loop**, always in this order:

1. **To rest.** Wherever the arm stands, it goes to its rest pose first, so every loop sets out
   from the same place by the same road.
2. **The front.** It rises and reaches out square in front of the thing with the gripper shut.
   The gripper opens, it paints the patch, the gripper shuts.
3. **1, the left side.** It goes out and round the thing's left flank, turning its hand for that
   side on the way. The gripper opens, it paints the patch, the gripper shuts.
4. **2, the right side.** The same, round the right flank, the hand turned for the right.
5. **Back to rest**, the hand going back to how it rests. Then the next loop, until you switch it
   off (or for as many loops as you asked for).

**The hand says what the arm is doing.** An open gripper means *spraying*; a shut one means
*not spraying*: on the way to a place, between places, and going to rest. The turn of the wrist
says *which side*. Where the gripper is when it is open, and where the roll is turned to for the
left and for the right, are angles on the Spray tab, the same angles the joints' cards show; and
so are the two ends of the swing of the base:

| | It starts at | |
|---|---|---|
| **Base from** | −35.5° | The two ends of the swing of the base over a whole loop. |
| **Base to** | 40.0° | The front is half way between them. |
| **Gripper open** | 46.0° | Shut is wherever the gripper rests. |
| **Roll at the left** | 70.8° | At the front the roll is as it rests. |
| **Roll at the right** | −122.9° | |

To choose one by showing it: put the joint where you want it (with its keys, or by hand with it let
go) and click **As it is now** beside the angle. An angle the joint cannot get to is taken as near
to it as the joint goes. None of this does anything to a can; it is a show. An arm whose gripper
or wrist roll is not calibrated sprays just the same without it, and says so in the log.

**The patch**, the same at each place, is painted twice over, crosswise (the red and the yellow
lines of the picture):

* **Red, twelve strokes across.** From the top-left: across, round and down a row, back across,
  and so on. The twelfth ends at the bottom-left.
* **Yellow, twelve strokes up and down**, over the same patch. From the bottom-left, where the red
  ended: up, round and along a little, down, and so on, ending at the bottom-right.

![The picture in a window of its own: the front sprayed, the left side being sprayed](docs/img/g26.png)

**It moves the way a spray gun is moved.** The rules a painter is taught are the rules it goes
by:

* **The gun is held square to the work and not fanned.** The tool is held level all the way: the
  arm carries it up and down, the wrist does not tip it. (It did tip it, to reach lower and
  higher. That is gone.)
* **The gun keeps moving.** A stroke does not come to a stand at its end. The tool goes a little
  way past the end of the stroke, moves over to the next one while it is slowest, and comes
  back picking its speed up: one round turn, with no stop in it. Over the middle of a stroke it
  goes at its full pace; towards each end it loses speed for the turn, gradually.
* **The three places are three faces of one thing, and they meet edge to edge.** The front is
  the front of the thing; *1* and *2* are its left side and its right side. This arm cannot turn
  its tool sideways or carry it round a corner, so it cannot face a flank: the sides are painted
  where it can reach, to the left and to the right of the front along the same sweep. That is a
  limit of the arm, not of the plan. In the picture the three patches lie side by side with
  nothing between them, and an upright line down the mesh marks each corner of the thing.
  Nothing of one place runs over another: where a place meets its neighbour, a stroke across
  stops 1.5 cm short of the corner and makes its turn there, touching the corner and not
  crossing it.
* **Straight, even, parallel passes; then the same again crosswise.** Twelve across, then twelve
  up and down over the same patch.

All of that is one movement. In a whole place the tool comes to a stand twice only: between the
strokes across and the strokes up and down, and at the end.

**Smooth before fast.** Before a patch is painted, its whole road is gone through on paper, two
millimetres at a time, and a speed is worked out for every step of it, such that no joint is ever
asked to turn faster than it is allowed, nor to pick up speed or lose it harder than it is
allowed; and the corners of that are rounded off, so that speed is picked up and lost gradually.
**Speed** chooses how much that is:

| Speed | The tool, over the work | A joint may pick up speed at | A loop takes about |
|---|---|---|---|
| *Slow* | 14 cm a second | 280° a second, a second | two minutes and forty seconds |
| *Medium* (where it starts) | 25 cm a second | 500 | a little under two minutes |
| *Fast* | 40 cm a second | 1000 | a little under a minute and a half |

*Medium* is the pace of a steady hand with a can. *Fast* is there, and it is less smooth: the
harder the joints are driven, the more every bit of slack in them shows. If the arm shakes at a
speed, take the one below; and if a joint shakes at any speed, **Setup → Servo tuning → Smooth**
is the setting for that (below).

**It keeps to its mark.** The green ring in the picture is where the tool is asked to be at this
moment, and the arm is where its servos say it is. The two are meant to be in the same place, and
the program now sees to it that they are, in three ways:

* **A servo always runs a little late.** It does what it is told a few hundredths of a second
  after it is told. So each joint is told where to be that much ahead of time. How late each
  joint runs is not a setting: the program measures it while the arm sprays and goes by that.
* **A loaded joint stands short of where it is sent.** The further out the arm reaches, the more
  its own weight pulls the shoulder and the elbow down, and the tool hangs under its line. That
  is worst at the two sides, where the arm reaches furthest. The program sees the difference and
  moves the joint's goal over, a little at a time, until the joint is where it should be.
* **The mark waits for the arm.** If a joint still falls behind (the servo has not the speed or
  the strength for this pace here), the plan slows its own clock until the joint has caught up.
  The tool then goes more slowly along its road. It does not cut the corner.

**Each loop learns from the one before.** Every loop runs the same road, so wherever the arm is off
its mark (its weight pulling it down out at a reach, the play in a gear at a turn) it is off the same
way, at the same place, every time. With **Learn from each object** on (it is, as it comes), the spray
writes down, every few millimetres along each road, how far each joint was off, and the next time
round asks that much more of it there, smoothed along the road and never more than 5°. Where a joint
was already at the end of what it can do, it learns nothing and lets go of what it had learnt, so it
does not push the arm harder there. On the simulated arm the third loop is about twice as close to
its mark as the first: on a heavy, soft one at *Medium*, 3.1 mm on the average becomes 1.5. 

**What it learns is kept.** It is written beside the settings (`roads.json`) as each road is
learnt, so the next spray of the same object, today or next week, begins where this one left off,
and its first object is as good as its third; the Log says *the arm knows 6 of these roads from
before*. It is only ever used on the road it was learnt on (the same object in the same place, the
same strokes, the same speed, the joints calibrated as they were). After the arm has been worked on
(a servo changed, a screw tightened, another gripper), click **Forget what it learnt** under the
switch: the next objects are painted as the first ones were, and it learns again from each.

![Measured: how close the tool kept to its mark, loop by loop](docs/img/g28.png)

**Measured.** Under *Smoothness* on the Spray tab are the numbers, for this loop so far and the whole
of the last: at each place, how far the tool was from its mark on the average and at the worst, and
how many times a joint stepped back while it should have been going on (a *stutter*: a servo that
sticks and lets go). Each loop also ends with a line in the log saying the same. These are what to
watch when you try a setting: *Fast response*, *Smooth* tuning, *Glide*, a different speed.

**Record this session** writes every tick to a CSV file (in a *sessions* folder beside the arm's
settings): the time, what the arm is doing, where on its road the spray is, and for every joint where
it was asked to be, the goal the servo was sent, where it read, its load, temperature and voltage;
then where the tool was by the arm's model, where it was meant to be, and how far apart they were.
Open it in a spreadsheet, or send it with a report of what the arm did.

**The servos glide between goals.** A hundred times a second each joint is told where to be. It
used to be told nothing else, and a servo told only that jumps at each new place with all it has:
a hundred small shoves a second, which is felt as a shudder and heard as a buzz. Now each goal
goes out with the speed the joint is going at, and the servo runs to it at that speed. The road is
the same; the servos are driven less than half as roughly. **Glide between goals**, under
*Smoothness* on the Spray tab, is the switch for it, and it can be changed while the arm sprays.
If your servos do not take a speed the way the program means it, they fall behind; the program
notices within a third of a second, switches gliding off by itself, says so in the log, and
sprays on as it did before.

**The picture moves at the pace of the arm.** The servos are read a hundred times a second and
the screen is drawn whenever it is drawn, so a frame usually falls between two readings. The arm
and the green ring are both drawn where they are at the moment of the frame (carried on from the
last reading at the speed of the last step), by one clock, so they move evenly and together.

Bottom left of the picture is how far the two are apart, in millimetres. On the simulated arm it
is about a millimetre at *Slow* and *Medium*. If it is much more on yours, the pace is more than
the arm can do there: take the speed below.

**Round the thing, and how wide: the swing of the base.** Seen from above (the *Top* view of the
picture) the loop is the arm's base, the thing in front of it, and the path of
the tool round it in three parts. How wide all that is, is set by how far the base is to swing:
**Base from** and **Base to** are the two ends of it, the angles the base's card shows at the far
left of the left side and the far right of the right side. They start at −35.5° and 40°. The
front is half way between them, and the path round the thing is made as wide for its depth as it
takes for the base to swing that far: a long flat oval, 45 cm across and 6 cm deep on an SO-101 for that
swing. Put the two further apart for a wider area, nearer for a narrower one; set further apart
than any path can take the base (about 40° either way on an SO-101, with the tool level), it is
given the widest there is, and the log says how far that is. A stroke across carries the tool's tip along its part
of the oval at the height of its row, at an even pace; a stroke up or down is a straight upright
line. None of that is the base turning on the spot: it takes the base, the shoulder, the elbow and
the wrist all moving together, each at a speed that changes all the way along. So the program has
the published measurements of the SO-101 in it (the lengths of its links and which way its joints
turn) and works out, a hundred times a second, where each joint has to be for the tool to be where
the stroke has it.

**Low and high.** The strokes go from 9 or 10 cm above the table up to 25 or 26, the tool level
all the way. That is as low and as high as the arm can carry a level tool everywhere on the path.

**If something goes wrong, it takes up again at the pass it was on.** A motor that lets go, a
servo that stops answering, the board itself unplugged or losing its connection: none of them
switches the spray off, and none of them is glossed over either. The arm stands still and the
status line says what it is waiting for (*… up and down 7 of 12 · waiting for elbow_flex*, or
*waiting for the board*). A motor that let go is held again by itself, by the same rule as
everywhere else (three times a minute at most, never while it is hot). When everything is
answering and held again, the gripper shuts, the arm goes back to where **the pass it was on**
began, the gripper opens, and it paints on from there: that pass again from its start, then the
rest of the loop as if nothing had happened. A joint that comes up against something is another
matter: that pass cannot be done, so it is said, and the arm goes on from the next one.

**What it cannot do.** The arm has no joint that turns the tool sideways: the tool always points
straight out from the base. So the tool's **path** goes round the thing, but its **aim** cannot be
turned in towards the flank. At the sides the spray goes past the flank at a slant rather than
square on to it. That is as near to going round something as these joints come; a nozzle that
sprays across the gripper, or a turntable under the thing, is what would do the rest. For the same
reason there is an end to how far the base can swing in all this, about 40° either way: going
round something in front is done mostly by reaching.

**Where the thing is taken to be, and how big.** In front of the arm as it rests. At **Full
range** it is the biggest thing of that width the arm can take the tool round, painted as low and
as high as it is carried all the way round, with room left for the turns. On an SO-101 with the
base swinging from −35.5° to 40° the path is 45 cm across and 6 cm deep, its middle about 29 cm
out from the base's axis, and the strokes go from 9.5 cm above the table up to 25.5. The program works it out for your arm from where
its joints were found to stop when it was calibrated, and says what it came to in the log when
the spray starts.

| On the Spray tab | |
|---|---|
| **Coats** | *One* (as it comes): each wide face gets its strokes across and no more, each thin side one stroke down its middle, and the gripper opens on the way to a face and shuts on the way from it. *Two, crossed*: strokes across and then as many up and down, the gripper opened with the arm standing. |
| **Strokes** | How many across a wide face, 1 to 16. It starts at 3. With one coat, fewer strokes are painted from further off (up to 18 cm), where the spray is as wide as they are apart; the box says how far off and how wide. |
| **Size** | How much of the biggest thing the arm can go round, and of its height: half, three quarters, or all (*Full range*, where it starts). |
| **Speed** | *Slow*, *Medium* (where it starts) or *Fast*: the table above. |
| **Loops** | *Until off*, or 1, 2 or 3, after which it stays at rest and the switch goes OFF by itself. |
| **The base and the hand** | The five angles above. |

These can be changed while Spray is off; they are kept between runs.

**The paint in the picture is where the tool was.** With one coat, the tip of the tool is worked
out a hundred times a second from what the servos read, and paint lands on the face around that
point, as far as the spray reaches from where the tool is held. That one grid is the picture, the
**Painted** meter and what the arm goes back over if anything is bare. The strokes are laid so that
it reaches every corner: the face is so many bands, a stroke along the middle of each, and 72% of
the spray's reach is counted on, so the arm may be over a centimetre off its mark and leave nothing
bare.

**Forecast: the arm's twin.** Under the picture the Spray tab says how long an object will take,
how many an hour that is, whether all of it gets painted and how long each face's strokes take,
before a stroke is made. It gets that by painting the object on a model of this arm (the same
program, on servos set to what this arm's own recordings show, its supply sinking as they push), a
hundred times as fast as the clock, every time a setting is changed. An object that cannot be painted
as it is set is said to be so there, with the reason. Once the arm has made an object, what it took
is shown against its twin: *As forecast*, or *Behind its twin* when it is a quarter slower or more,
which means something is holding the arm back that the model has not got (Setup → Connection says
whether it is the supply). The twin writes nothing and changes nothing. With twelve strokes each way a
loop takes about two minutes at the medium speed.

**What makes every loop the same.** It is a fixed list of legs, always run in the same order and
the same direction. Each leg takes a time worked out beforehand, to the tick, and the next is not
begun until the joints are within three degrees of where the one before sent them. Each loop
starts and ends at rest. And nothing is added to a joint's goal while it sprays to make up for a
load (the *Hold exactly* trim): that belongs to the pose it was measured in. On the simulated arm
three loops running at *Medium* took 121.35 s each, with every joint ending every stroke and every
turn within 0.1° of where it ended it the loop before, the tool never more than 3 mm off the path
it was meant to be on (at any size and speed, *Fast* included), and never more than 0.6° from
level.

**If your arm does it the wrong way round.** The measurements say how an SO-101's joints turn, not
which way a particular servo counts. The program takes the base to count up to the right, and reads
the shoulder and the elbow off the rest pose (an SO-101 rests with its shoulder right back and its
elbow folded, so the ends of their travel they rest at say which way they count). If that is wrong
for your arm, two switches on the tab put it right:

| What you see | Switch on |
|---|---|
| It goes to the **right** side first | *It goes to the right side first* |
| Rising from rest it leans **back**, or dives, instead of reaching forwards | *It reaches back, or down, instead of out* |

**The first time, run it with nothing in front of it and a finger on `Space`.** The paths are
worked out from the arm's published measurements and from where your arm's joints were found to
stop when it was calibrated. If a joint's travel was cut short then (by the table, say), the
program's idea of where that joint is will be off by as much, and so will the height and the shape
of the strokes. The tool comes down to 8 cm above the table, goes up to 27, reaches from 22 to
about 36 cm out, and swings as far to either side as the base is set to.

**STOP is a software stop.** It holds every servo where it is, which is what an industrial robot
calls a protective stop, and it relies on this computer and the USB link to do it. It is not an
emergency stop, and nothing in this program is a safety function. Keep a switch in the servos'
power line within reach whenever the arm moves.

**Moves it makes by itself are slow at the tool.** Going to rest, going home, going back to a pass
after a fault, and going to each place: in all of them the tip of the tool is kept under a quarter of
a metre a second, the speed industrial robots keep to when people may be near. The strokes keep
their own pace, and the keys their own speed.

**Space holds it; it does not end it.** `Space` (the red **STOP**) stops the arm dead, exactly
where it is, with the gripper as it was. The spray is then *on hold*: its switch stays ON, the
status line says *on hold*, and the picture keeps everything that was sprayed, with the green ring
standing where the tool was stopped. Press `Enter` (or click **Resume**) and it carries on from
that very spot, in the middle of the stroke if that is where it was, setting out gently from a
stand. It does not go back to the start of the stroke, of the place or of the loop. It can be
stopped and carried on as often as you like. To end it instead, click its switch while it is
stopped: the arm then stays where it is. (Nothing can be changed on the Spray tab while it is on
hold, since it is still the same loop.)

![Stopped in the middle of a stroke: the spray is on hold, and carries on from there](docs/img/g27.png)

That is not the same as a fault. A motor that lets go or a board that is lost makes it go back to
where the pass began, because the arm sagged meanwhile and the pass is spoilt. A stop spoils
nothing.

**It is a latch, like the dance.** While it is on, the move keys are ignored and the window can be
hidden. It ends when you click the switch again or click **Rest** (straight back to rest), or when
the loops you asked for are done (it is at rest already). Switched off while the board is away, it goes to rest when the board is back. Dance and Spray
cannot both be on: switching one on takes the arm from the other. The gripper opening is a signal
and presses nothing; if your can needs its nozzle held down, that is not done yet.

#### How much is painted

Under the picture, **Painted** shows how much of the object in front of the arm has paint on it: one
big number for the whole object, and a bar for each face (front, left side, back, right side). A bar
turns green when its face is painted all over. Paint is counted where the spray was open over the
object while the tool was where it should be, so a stroke the arm had to leave out, or one where it
was too far off its mark, leaves its patch bare and that face under 100%. The Log says of each object
whether it was *painted all over*, or how much and which face fell short.

The arm deals with a bare patch itself first: when a face's strokes are done and some of it is bare,
it goes over those patches (the Log says *the arm goes over what is bare*) before it leaves that
face. **Go over bare patches by itself**, lower on the Spray tab, turns that off. Under the bars,
**Film** says how even the coat is: how much of what is painted has under half the average coat,
and how much has over twice (the ends of the strokes, where the tool turns with the paint open).

**Production**, under Painted, counts the objects made since the program was started, and every
object is a line in `production.csv` beside the settings (open it in Excel or LibreOffice).

**Steadiness**, in the Measured box, answers "is it shaking?" with a number: how far the joints are
thrown over the speed they are asked for. Under 1.75 on the strokes across is *Steady*, 2.2 or more
is *Shaking*. If an object reads as shaking, the next one's strokes
across are given more time, by themselves.

#### Operator mode

**Setup → Operator mode**: type a PIN and click **Set PIN**. From then on the window opens locked:
the Spray switch, **Rest**, **STOP**, the picture, the meter, By hand and the production count, and
nothing else. To set the arm up, type the PIN in the box at the top right and click **Unlock**.

#### A motor that turns the object

If a motor on the arm's own chain turns the object (a seventh motor), choose it under **Object →
Turntable**. Turn it to the low end of its travel with the object's front towards the arm and make
that its rest pose; it then goes a quarter of a turn each time the object is to turn.

#### By hand

If something is left bare, take the tool yourself. With the spray on, click **By hand** (or press
**M**). The program waits where it is, and the arm brings the tool to the middle of the face that is
towards it, with the paint shut. Then:

| Key or button | Does |
| --- | --- |
| `←` `→` `↑` `↓` | Move the tool over the face. It stays the right distance off the face and stops at the face's edges. |
| `Shift` held | Slowly, for a small patch |
| `P`, or **Open the paint / Shut the paint** | The paint: the gripper opens (spraying) and shuts (not spraying) |
| `O`, or **Turn the object** | The arm stands clear, the object goes a quarter of the way round, and the arm comes back to the new face |
| `M`, or **Back to the program** | The paint is shut, the object goes back round to where the program had it, and the program takes up at the stroke it was on |
| `Space` | STOP, as always. `Enter` gives the tool back to you, with the paint shut. |

![Painted, and the tool by hand](docs/img/g26.png)

In the picture, what is still bare on the face in front of the arm is tinted blue, and what you paint
appears as you paint it; the meter counts it as painted by hand. By hand is refused while the object
is turning or the conveyor is moving (there is no face in front of the arm then): wait for it to stop.

### Servo tuning (shaking, bouncing, a weak arm)

Each servo has its own position loop, and how stiff it is lives in the servo. On the **Setup** tab,
*Servo tuning* chooses it:

* **Factory** (the default) — the servo's own setting, untouched. Brisk and firm. Start here.
* **Smooth** — half the factory gain. This is what LeRobot, the reference software for the SO-101,
  writes into this arm's servos so the joints stop without shaking. It is softer and slower to
  answer; choose it only if a joint shakes when it stops.
* **Strong** — the factory gain with more damping and full torque, and the servo's habit of backing
  off to 20 % output after two seconds above 80 % load turned off, so the arm never goes weak
  mid-move. The temperature (70 °C) and current protections stay on.

Every setting also tells the servo to answer at once rather than after its factory half-millisecond,
which makes the readings on screen fresher. Smooth was the default in version 0.2.0 and made the arm
feel slow; a Smooth saved by that version is replaced by Factory the first time this one runs.

**Hold exactly** (the switch under it, on by default): a joint that carries weight stands a degree or
three short of where it was sent; that is how the servo's own loop behaves. With this on, a joint
that is standing still has its goal moved, slowly, until the reading is where it should be (within
4°). Rest, Home and the end of every move land on their number. If a joint ever creeps back and forth
at rest, switch this off and say so.

**Fast response (experimental)**, off by default. Each STS3215 has two settings of its own that are
not in Feetech's published table (registers 85 and 81, both forgotten whenever the servo loses
power). Others measured that, as shipped, they make a servo wait some 50 ms before it starts after a
new goal and halve how fast it then slews, and that turning them off cut that delay from 63 to 84 ms
down to 18 to 27 ms. This switch turns them off, streams every goal with no acceleration ramp (the
first only stays off while the second is 0), and keeps them so: the program looks at one servo every
three seconds and puts them back if a power dip has reset them, and does the same whenever it holds a
servo again. It is experimental because those measurements are other people's, on other arms. Turn
it on, run the spray, and compare the numbers under the spray picture; if a joint shakes or
overshoots, turn it off.

**Protect the gripper**, off as it comes. The gripper gives up a squeeze that goes on too long sooner
(it backs off after two seconds above 25 % load) and protects itself at a lower current, as LeRobot
sets it, so that it cannot burn itself out holding something shut. LeRobot also halves the gripper's
torque; this program does not, because that halves how fast it can move too, and the dance and the
spray move it at full speed.

A servo takes these settings only while unpowered, so a joint that is holding gets them the next time
it is let go; the tab says how many are waiting. Each card shows the servo's load in %: orange above
60 %, red above 80 %. If a joint sits at 80 % or more for a second the status line says so — that
joint is carrying more than it comfortably can where it is, and no setting changes the physics.

### A joint that will not move

The program never lets a joint's goal get more than 8° ahead of where the joint really is. So a
joint that is blocked is pushed against gently, not wound up, and stops pushing when you let go.
When a joint asked to move has stood still for most of a second, the status line says which joint,
its load and voltage, any error the servo reports, and the likely cause: its protection has cut in
(Let go, then Hold, resets it), the supply is sagging, it is pushing with all it has, or the servo
reports nothing wrong, in which case look at the joint: something in its way, or a horn slipping on
the shaft.

### Re-calibrating a joint from scratch

Simply calibrate again (section 5): either way replaces whatever was stored. To wipe one joint
completely: Calibrate tab → **One joint at a time…** → **More** → *Clear this joint's calibration*.

---

## 5. Calibrating

A servo only knows a number from 0 to 4095. Before calibrating, the program takes where the arm
rests as 0° and knows nothing about where the joints end. Calibrating finds, for each joint, the two
numbers where it has to stop, and makes the dead centre between them 0°. After that the program never drives a joint
into its end. You do it once: it is stored inside the servo and remembered in the program.

### Most of the time there is nothing to do

- **An arm that was calibrated before is ready when you plug it in**, on any computer, even one
  that has never seen it: the program reads each joint's zero and travel out of the arm's own
  motors and says so in the Log (*Calibration read from the arm's own motors*). Nothing is measured
  and nothing moves. Where the arm lies at that moment is taken as its rest pose, so plug it in
  folded up, as it rests. (If it was not, put it at rest and use **Setup → Rest pose**.)
- **A new motor is measured by the arm itself.** When the program finds a motor that has no
  calibration in it (a brand-new arm, a motor you replaced, one more motor on the chain) a blue bar
  appears across the top: *New motor … the arm measures it by itself in 8 s. Keep clear of the arm.*
  Leave it, and the arm runs that joint gently to both its ends, exactly as **Self-calibrate** does,
  and only that joint. **Do it now** skips the wait. **Not now** leaves the motor alone until you
  click **Calibrate** yourself. **Space** stops it at any moment, as it stops everything.

  ![A new arm about to calibrate itself](docs/img/g27.png)

- To turn that off: **Setup → Calibrate new motors by itself**.

What the program cannot do for you is in section 6: two motors that answer on the same ID have to
be given their own IDs one at a time.

The rest of this section is for when you want to calibrate yourself.

Open the **Calibrate** tab (the **Calibrate** button on the orange banner takes you there).

![The Calibrate tab](docs/img/g13.png)

There are two ways. Both end with exactly the same thing stored; they differ in who moves the joints.

### By hand (always works)

Nothing moves by itself. You turn each joint; the program watches.

1. Click **Calibrate by hand**, read the note, hold the arm, click **Start**. The joints go limp.
2. Every joint's dot starts **dead centre** on its bar: the middle mark is where that joint was
   when you clicked Start. Take one joint. Turn it gently until it stops, then the other way until it
   stops. The bar grows left and right from the middle as you go, its word changes from *move me* to
   *measured*, and it gets a green tick. Then the next joint. A joint that turns all the way round
   with no ends (the wrist roll): turn it one full turn.

   ![Move each joint](docs/img/g11.png)

3. Click **Save**. A joint you did not move is simply left for another time.
4. The last screen says what was calibrated. The arm is still limp: hold it where you want it and
   click **Hold the arm**.


**A range that went round the end of the scale is refused.** A servo counts from 0 to 4095 and then
starts again at 0. If a joint's middle was set near one end of its travel, moving it by hand can carry
its reading over that point, and the two ends found are then the wrong two: nearly the whole scale.
A joint that has ends but measures more than about 45° beyond what a joint of its kind has (the wrist
roll, which has none, is the exception) is not stored; the log says which, and what to do.

**Export for LeRobot**, under the calibrate buttons, writes this calibration in LeRobot's format for an
SO-101 follower, so the same arm can be driven by LeRobot without calibrating it again there. The log
says where the file is, and where LeRobot looks for it (named after your robot's id). Directions are
left as LeRobot has them; check one joint moves the way you expect before relying on it.

### Automatically (the arm does it)

![It asks first](docs/img/g14.png)

1. **Put the arm at rest**: folded down so it stays there by itself. (If you saved a rest pose
   before, the arm goes there by itself first.)
2. **Clear the space around it**, click **Self-calibrate**, read the question, click **Start**.
3. Keep your hands away. One joint at a time: it moves slowly one way until something stops it,
   comes back to rest, moves the other way until something stops it, and comes back.

![While it runs](docs/img/g15.png)

The sheet shows the same bars as the by-hand screen. Every joint's dot starts dead centre, on the
mark that is where the joint rests; the joint being measured runs one way, comes back to the middle,
and runs the other way, and its bar grows from the middle as it goes.

**Space stops it at any moment**; so does hiding or closing the window. It pushes gently (the same
light push whatever supply the arm is on) at about 45° a second. One to two minutes for six joints.

![The result](docs/img/g16.png)

Every joint gets a line:

| It says | It means |
|---|---|
| **Calibrated** — *travels 188°, from −94° to +94°, rests at −93°* | Both ends found and stored. **Rest** brings it back to where it started. |
| **Calibrated** — *turns all the way round* | Nothing stopped it. It may use nearly the whole turn. |
| **Needs you** — *moved 70°, where a joint of this kind has about 200°* | Something stopped it early: the table, another part of the arm, or the arm's own weight. **Nothing was stored for it**, because a travel that short would be wrong. Click **Do the rest by hand**. |
| **Needs you** — *ran to the end of what its encoder can count* | Its travel goes on past the place where the servo's count starts again from nought, and the arm cannot be driven through there until the joint has a zero. Same button: by hand it is measured straight through. |
| **Needs you** — *moved only 3°* | It is blocked where the arm rests, or its motor is not turning it. Same button. |
| **Needs you** — *could not get to its rest pose* | The saved rest pose is blocked. Nothing was measured. Put the arm at rest by hand, Setup → Rest pose → **Use this pose**, and run it again. |

**Do the rest by hand** lets go of only the joints that are not calibrated yet; the others stay as
they are and keep holding. So a normal session on a new arm is: Self-calibrate, then by hand for the
one or two joints the arm could not swing freely from where it rests.

Be clear about what the automatic way can and cannot do: it finds where a joint *stops*, and it
cannot know *why*. That is why it compares what it found with what a joint of that kind normally
has, and refuses to store a travel that is obviously too short rather than give you wrong limits.

### A joint whose travel runs past the end of the encoder

A servo's encoder counts from 0 to 4095 and then starts again from 0. When an arm is assembled, each
horn is meant to go on with the servo at the middle of that count and the joint at the middle of its
travel, so the joint never reaches the place where the count starts again. Not every arm is built
that way.

When you calibrate such a joint **by hand**, the program counts straight on through that place, and
then asks the servo one question (with the joint unpowered, and putting everything back): given a
zero that pushes a reading past the end of the scale, do you carry it round, or not? The answer is
written on the status line and in the log.

* **It carries it round**: the joint is calibrated like any other, 0° dead centre, and can be driven
  right through that place. Nothing for you to do.
* **It does not**: no zero can make that joint's readings run straight from one end to the other, and
  the program says so instead of storing something wrong. The cure is mechanical: take the horn off,
  turn the servo to the middle of its count (reading about 2048 under **On the bus**), and put the
  horn back with the joint in the middle of its travel.

### One joint at a time

For redoing a single joint, choosing its 0°, or setting its direction. On the **Calibrate** tab
click **One joint at a time…** (a card's own **Calibrate** button opens it for that joint).

![Calibrate](docs/img/g2.png)

**Step 1 — Set the zero (optional).** Calibration already put 0° in the middle of the travel. To make
another pose 0°: **Let go**, put the joint there, **Set zero**. If the program says that pose cannot
be its zero, the travel from there would run off the end of what the servo can measure; choose a pose
nearer the middle.

**Step 2 — Measure the travel.** Click **Start**. Move the joint slowly by hand to one end, then the
other. Click **Save travel**. The limits are stored in the servo, 2° inside each end. For a joint with
no ends, switch on *No end stops* and click **Save travel** without measuring.

**Step 3 — Check the direction.** Click **Nudge**: the joint moves 5° and comes back. If it moved the
opposite way to what you expect for the "+" key, switch on **Reversed**. This only flips the keys and
the readout.

Under **More**, *Clear this joint's calibration* puts the servo back to offset 0 and the full turn.

---

## 6. Setting up a brand-new arm (servo IDs)

Every new servo answers to the same address, **ID 1**, so a new arm with six servos plugged in cannot be
told apart (the program says *Check IDs* when that happens). Number them **one at a time, each plugged
into the board alone**, on the **Setup** tab:

1. Plug in **only the base servo**. It appears by itself as ID 1 and becomes joint 1. It keeps ID 1.
2. Unplug it. Plug in **only the second servo**. Under *Give a servo a new ID*, set **1 → 2**, click
   **Assign**, confirm. It is now ID 2 and joins the arm as joint 2.
3. The same for the rest: 1 → 3, 1 → 4, 1 → 5, 1 → 6.
4. Plug the whole chain in. All six appear.

The program refuses to assign if more than one servo answers on the ID, and it checks afterwards that the
servo really moved to the new ID.

**Numbered by the arm.** If no joint of the arm has ID 1, a new motor (they are all ID 1) is given
the next free ID, added and measured by itself as it is plugged in. An arm whose own joint has ID 1
gets there with one click, with the arm at rest: **Setup → Give a servo a new ID → Keep ID 1 free
for new motors**.

Once every servo has its own ID there is nothing more to do: the arm finds them, adds any it does
not have yet as joints, and measures them by itself (section 5). The same goes for one more motor
added to the chain later, as long as its ID is not one the arm already has: give a new motor (ID 1)
a free ID first, alone on the board, if the arm has an ID 1.

On the Setup tab you can also rename joints (click the name, type, press Enter). Each joint's **More**
menu finds it (the servo wiggles), moves it up or down the list (the order decides which key drives which
joint), or removes it from the arm. Renumbering is under *Give a servo a new ID*.

---

## 7. LiDAR (simulated)

The **LiDAR** tab has a laser scanner at the arm's base. For now it is simulated; [LIDAR.md](LIDAR.md) is the guide to fitting a real one.

1. Switch on **Simulated LiDAR**. The tab shows a factory floor at its real size, in three dimensions: the arm drawn the size of a FANUC paint robot (2.80 m reach; on its base, about four and a half feet tall folded at rest and about 2 m at work), its booth and conveyor at the same scale, people 1.7 m tall, and the shop round it laid out as in the team's model (the cabinet, the cart, the benches, the racking and the rest). On the floor are the red **danger zone** (3.34 m round the arm), the amber **warning zone** outside it and the dashed ring of the arm's reach; the pale fan is what the scanner sees. What stands fixed on the floor never holds the arm, even inside the danger zone: the scanner has learnt the empty floor. The toolbar shows **LiDAR · Clear**. Drag the picture to turn it, use the wheel to zoom, and the button at its top right to open it in its own window. **From above**, further down, is the same floor as a map.
2. **Send a person in**, or **Put something down**. When anything is inside the danger zone for two scans running, the arm is held where it is: the banner says **Held by the LiDAR**, the toolbar says **LiDAR · Arm held**, and a spray goes on hold. Keys move nothing.
3. When the danger zone has been clear for a second, the arm goes on by itself: a spray carries on from where it stopped, and a dance that was on hold goes on. **Clear the floor** takes everyone and everything out.
4. **People come and go by themselves** brings someone in by a door every few seconds; most cross the floor outside the zones and hold nothing up. **The LiDAR fails** stops the scans: a scanner that cannot see holds the arm until it sees again.
5. **Danger zone** is a slider: drag it to set how far from the arm the zone goes, from 1.0 to 8.0 m. The zone on the floor follows the slider as you drag, and the setting is remembered when you let go. **Recommended** puts it back to the distance worked out for the arm (3.34 m). Nearer than that is for trying things in the simulation only; the tab says so in amber.

The Spray tab shows the same shop round the cell, with none of the LiDAR's zones, scan or people in it.

Resume is refused while something is still inside. Pressing STOP while the LiDAR holds the arm makes it your stop: it stays stopped until you resume it.

## 8. Leader arm (optional)

![Leader tab](docs/img/g4.png)

If you have a second arm, you can move it by hand and have the first arm copy it.

1. Plug the leader in. Either on the **same board** as the first arm — then its servos need their own IDs,
   for example 7 to 12 — or on a **second board** on another USB port.
2. On the **Leader** tab choose where it is plugged in and click **Connect**, then **Scan** to see its IDs.
3. For each joint, type the leader servo's ID. Choose *same angle* for joints that are the same on both
   arms, or *stretch to fit* for a trigger that drives a gripper.
4. For each joint: put the leader at the same home pose as the first arm and click **Set zero**; click
   **Measure**, move it end to end, click **Save**.
5. Press **L** or click **Leader arm** in the top bar. The first arm now follows. Press **L** again, or click
   **Keyboard**, to stop. **STOP** works as always.

When following starts, and after a **STOP** is cleared, the arm walks to where the leader is at the
chosen **Speed** rather than whipping there, then tracks it closely.

A joint only follows once *both* its leader servo and the first arm's joint are calibrated.

---

## 9. When a motor misbehaves

### Whatever goes wrong, the arm ends at rest

That is the rule the program follows whenever the arm is **not dancing**. When a motor fails,
whatever the arm was doing is over (a move, the leader arm, a self-calibration), and every joint
that is being held goes back to its rest pose, all together and unhurried (60 °/s). The status line
says what happened and that it is going back.

**The dance is the exception**, because it is a latch: a fault does not switch it off. There the
motor is put right and joins in again, and the arm goes to rest when you switch the dance off (see
*Dance* in section 4).

| What went wrong | What the arm does |
|---|---|
| A motor cuts out (a power dip, its overload protection) | It is held again, and the whole arm goes to rest. |
| A motor stops answering (its cable, its power) | The others go to rest at once. It follows as soon as it answers again. |
| A motor cut out too hot, or three times in a minute | It is left free to cool; the others go to rest. Once cool it is held again and goes to rest too. |
| The board itself stops answering (USB out) | Nothing can be asked of the arm while it is gone. The moment it is back, the arm goes to rest. |
| The leader arm is lost | The follower goes to rest, in keyboard mode. |
| A self-calibration with the window hidden or frozen | It ends, and the arm goes to rest. |

Three things it will not do, on purpose:

* **It does not move a stopped arm.** After `Space`, the arm stays exactly where it is whatever
  fails, and after the stop is cleared too. Click **Rest** when you want it back.
* **It does not power up a joint you left free.** Only joints that are being held go to rest. An arm
  nobody is holding is not woken up because a cable came loose.
* **It cannot move a motor that is not answering or has no power.** That joint stays (or sags) where
  it is until it is back; then it follows the others.

Know this before you put a hand in: **an arm that was being held moves by itself when a lost motor
or a lost board comes back.** `Space` stops it.

### What the program fixes by itself

* **A servo that cuts out** — its power dipped, or it pushed too hard for too long and its own
  protection switched it off. The program holds it again and sends the arm to rest, and says so on
  the status line. It does this up to three times a minute; a servo that keeps cutting out is being
  asked for more than it has, and is then left free with a message saying so.
* **A servo that is too hot** (65 °C or more) is not held again until it has cooled below 55 °C.
* **A servo whose protection has tripped** while it is still switched on gets its power cycled, which
  is what resets it.
* **Settings that would stop a servo working** (left in the wrong mode, a travel that makes no
  sense) are put right as the arm connects.

All of this can be switched off on the **Setup** tab: *Fix faults by itself*.

### Check & fix

When something looks wrong, click **Check & fix**. It is on the banner that appears above the cards
when a joint has a problem, beside any *Problem* on the status line, and on the **Setup** tab. Each
joint is checked in turn — its settings are repaired if they are wrong, its saved calibration is
written back if something else changed it, a tripped protection is reset — and then it is asked to
move about 3° and back, to prove the motor works. Keep a hand near the arm: a joint that is holding
is let go for a moment while it is repaired.

![The check](docs/img/g12.png)

Every joint gets one of three words:

| Word | What it means |
|---|---|
| **Works** | Nothing wrong. |
| **Repaired** | Something was wrong, it has been put right, and the joint moves again. The line says what it was. |
| **Needs you** | Software cannot repair this. The line says what to do: push a cable in, switch the servo power on, let it cool, free a joint that is blocked, or replace a servo that turns freely by hand but not under power. |

### Hardware report

![Setup: Hardware report](docs/img/g18.png)

**Setup** tab, bottom: **Hardware report**. Put the arm at rest and click it. In a few seconds the
program reads everything stored in every servo, times the bus, and lets each joint go for a moment
and moves it 3° and back, recording exactly what it did. Nothing is changed.

![The report](docs/img/g17.png)

It also shows each servo's *Phase* byte as it is, what the two response registers 85 and 81 hold, and, for an FTDI adapter on Linux, its latency timer. That timer holds every reply
back up to 16 ms as the adapter comes, longer than a tick of the control loop; **Fix access** now sets
it to 1 ms for good, and the log says so on connecting when it is still long.

The result is a text file saved next to the program (the window shows where), and **Copy the whole
report** puts it on the clipboard. When the arm does something you do not expect, make a report and
send it with your description: it says what firmware the servos have, how they apply their zero, how
fast the bus answers, how long a joint takes to start moving, and whether the supply dips when it
does. That turns "it feels wrong" into numbers somebody can act on.

The program also keeps a running log of everything the status line ever said, in `servoctl.log`
beside its settings file (`~/.config/servoctl/` on Linux, `%APPDATA%\servoctl\` on Windows).

---

## 10. If something is wrong

| You see | What to do |
|---|---|
| Windows: *This app can't run on your PC. To find a version for your PC, check with the software publisher* | You started `servoctl-64bit.exe` on a 32-bit Windows (or a copy of servoctl from before 1.0.0-beta.64, which had only that one). Start **`servoctl.exe`**: it runs on every Windows. |
| Windows: *servoctl could not open its window on this computer* | Neither OpenGL nor Direct3D 12 could be had. Install the graphics driver: Settings, Windows Update, Advanced options, Optional updates, Driver updates. |
| Windows: the Log says the window *is drawn with Direct3D* | Nothing to do. This computer's graphics driver has no OpenGL 2, so the program draws another way. If the window feels slow, installing the graphics driver makes it quick. |
| Linux: *could not open its window* in the terminal | There is no desktop to open it on (SSH, no screen), or the graphics libraries are missing: install `libgl1` and `libegl1` (Debian, Ubuntu) or `mesa-libGL` (Fedora). |
| *Waiting for the servo board — plug it in by USB* | No USB serial device is present. Cable? Try another USB port. |
| *A board is there but no servo answered* | The board is found but nothing replies: servo power off, or the cable from the board to the first servo. It keeps trying. |
| *Board found, no permission* (Linux) | Click **Fix access** (section 2). |
| *… is in use by another program* | Something else has the port: the Godot bridge, a serial monitor, or on Linux `ModemManager` probing a new device for its first half-minute. Close it, or just wait — the program retries every few seconds. |
| Ubuntu: the board vanishes seconds after plugging in | `brltty` (a Braille-display service) grabs CH340 chips. `sudo apt remove brltty`, replug. |
| After clicking Rest the keys do nothing | That was versions before 0.3.0: Rest waited for every joint to arrive and held the keys until it had. It no longer waits for anything. |
| Everything feels slow | Setup tab → *Servo tuning* → **Factory** (Smooth is softer and slower). Speed **Fast** is 240°/s, close to all the servo has. |
| A joint shakes or bounces when it stops | Setup tab → *Servo tuning* → **Smooth**. If it is already Smooth and it creeps back and forth at rest, switch **Hold exactly** off. |
| A joint will not move, or stops short of where it was sent | A loaded servo sits short of its goal. Make sure **Hold exactly** is on (Setup tab); if the arm also goes weak, set *Servo tuning* to **Strong**, and that the joint is holding (not Free) — the card shows its load in %. See *Servo tuning* in section 4. |
| The arm goes weak after pushing for a while | The servo's overload back-off (factory 80 % load for 2 s → 20 % output). *Servo tuning* **Strong** turns that off; the servo then works until it is too hot. Give it rest. |
| *… has been at 80% load for a second* | That joint is near its limit in that pose. The arm is heavy for it there: counterweight it, or avoid the pose. |
| A joint is stuck, weak, or shows **Fault** | Click **Check & fix** (section 9). It repairs what software can and says plainly what it cannot. |
| **Not answering** on a card | The servo is not replying. Check its cable and the servo power. If the arm was being held, the others go to rest; it is asked again every half second, comes back by itself, and then goes to rest too. |
| *… let go by itself — power dip or overload* | The servo rebooted or its protection cut in: it is now **Free**. Click **Hold** when it is safe. |
| *… is at 60 °C* | Let the servo rest. It protects itself at 70 °C by cutting out — and the arm would fall. |
| *The servos see only 4.2 V: their power supply is sagging* | The supply is missing, too weak, or its plug is loose. About 5 V is normal for a standard SO-101 (its "7.4 V" servos run from a 5 V supply), about 12 V for a 12 V arm. |
| *Slow USB adapter: a reply takes 16 ms* | An FTDI adapter with its default latency timer. It works, but the loop runs slower; set the timer to 1 ms (below). |
| *Keys let go: the window stopped answering* | You held a key while the window lost focus or froze. Nothing moves; press again. |
| *Leader arm lost* | The leader's cable or board went. The arm goes to rest, in keyboard mode. Reconnect on the Leader tab and press **L**. |
| *The control loop crashed* | A bug. The servos keep holding where they are; close and reopen the program, and send the Log. |
| The window is cut off at the bottom | On a small screen (1366 × 768) the program shrinks the whole window to fit on its own; if it still does not, press **Full screen**. |
| *The board stopped answering* | The board was unplugged. The program looks for it again by itself; if the arm was being held, it goes to rest as soon as the board is back. |
| Red text at the bottom | Click **Log** to read it. Most messages say what to check. |
| The loop rate (second row) is well under 100 Hz | The USB adapter is slow. FTDI adapters have a "latency timer" set to 16 ms by default: Windows → Device Manager → the COM port → Properties → Port Settings → Advanced → Latency Timer → 1. The Waveshare board needs nothing. |
| A joint moves the wrong way for its key | Calibrate tab, Step 3: switch on **Reversed**. |
| A joint stops short of where it should | Its saved travel is too small. Calibrate tab, Step 2: measure again, moving all the way to each stop. |
| *The servo's zero has changed* | Something else re-zeroed the servo. Calibrate Step 1 again. |
| The arm went limp and fell | Something clicked **Let go**, or the servo power dropped. Click **Hold all** on the Setup tab once power is back. |
| Two servos answer on one ID (an **(!)** in the scan) | Unplug all but one of them and assign IDs one at a time (section 6). |
| Text is too small | **A+** in the top right. |

Settings (names, calibration, leader, text size) are kept in one file:
Windows `C:\Users\<you>\AppData\Roaming\servoctl\arm.json`, Linux `~/.config/servoctl/arm.json`.
(With a `servoctl-data` folder beside the program, it is kept in that folder instead.)
Delete it to start over; the servos keep their own calibration. It is written safely (a crash cannot
leave it half-written), and a file that cannot be read is set aside as `arm.json.broken` rather than
silently replaced.

---

### The connection drops out, or it is slow on another computer

Look at **Setup → Connection**. It counts, since the program was started:

- **Power dips.** Several motors went silent together while their supply read low. That is the
  servo power, not the USB cable. A long or thin lead from the supply to the board loses volts as
  the arm works harder: put the supply at the arm, on a short thick lead.
- **Motors silent** (with the power steady) and **board lost.** That is the data: the USB cable or
  its plugs. USB allows 5 m at most; at that length use an *active* cable (one with a repeater
  built in), not a plain extension lead.
- **This computer.** How late a tick has been, and how long a frame takes to draw. On a slow
  computer the window draws less often by itself, and leaves the picture on the Spray tab out; the
  arm is driven the same.

## 11. Trying it without an arm

`servoctl --mock` (Linux) or `servoctl.exe --mock` (Windows, from a command prompt or a shortcut with
`--mock` added) runs a pretend bus with six servos that move. Everything in this guide works on it,
including calibration: the first time it is started it calibrates itself, as a new arm does, and it
remembers that afterwards. Use it to learn the keys before touching the real arm.

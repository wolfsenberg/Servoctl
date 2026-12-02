# servoctl — design notes

Why the interface looks and behaves the way it does. Written so the next person changing it knows
which choices are load-bearing. The audience is anyone from 20 to 80 standing at a bench, often with
one hand on the arm, who has never read a manual.

## One system

Everything is drawn from `src/theme.rs`, so there is exactly one of each decision:

| Thing | Value | Why |
|---|---|---|
| Control height | 36 pt (30 pt for quiet row actions) | Big enough to hit without aiming (Fitts's law); the same everywhere so nothing has to be judged |
| Corner radius | 10 pt controls, 16 pt cards | One radius family reads as one object; the larger card radius makes the containment obvious |
| Gutter | 12 pt between cards, 20 pt between sections | Gestalt proximity: things that belong together sit closer than things that do not |
| Type | Inter (regular / medium / semibold) for words, JetBrains Mono for numbers that change | Inter is designed for screens at small sizes; a monospace number does not jitter sideways as digits change, so the eye can track it |
| Type scale | 24 title · 18 heading · 16 strong · 15 body · 13 caption · 34 hero number | Five steps, each a visible jump, so hierarchy is read, not inferred |
| Accent | one blue | Blue means "this is the thing to press next" or "this is selected" and nothing else |
| Green / orange / red | fine · needs you · stop or danger | The traffic-light mapping people already own. Never colour alone: every colour has a word beside it (colour blindness; fatigue) |
| Text size | A− / A+ in five steps, remembered | Presbyopia starts in the forties; one setting, set once, never asked about again |
| Light / dark | both, remembered | Bright rooms and dim ones; some people read dark-on-light far better |

## Two window sizes, nothing else

Windowed mode is a fixed 1280 × 800 that cannot be resized, so every card and control is always the
same size in the same place: a hand learns where things are. Full screen (F11) keeps every size and uses
the extra room for more columns of cards. Text size is limited to three steps for the same reason — at
the largest, every row still fits the fixed window with nothing overlapping; the cards scroll instead.

## What goes where, and why

**The stop is top right, filled red, the largest control on screen.** A corner is the easiest target
on a screen (the cursor cannot overshoot it), and the top right is where a right-handed person's mouse
rests. When the stop is on, the toolbar's button turns into a yellow *Resume*, and a yellow band appears
under the toolbar that says, in a sentence, what is happening and what to do. The state cannot be
missed and cannot be misread.

**The angle is the biggest number on each card.** It is the one thing the operator looks at while
holding a key. It shows the servo's last reply as it is, with no easing: what is on screen is what
is true, a hundredth of a second ago at most.

**Every state is a word in a capsule** — Holding, Free, Moving, Stopped, Not answering, Fault — with a
hover explanation. "Free" was chosen over "limp" or "torque off": it says what the joint will do (move
by hand) rather than what the electronics are doing.

**The two jog buttons are the widest targets on the card and sit on the left**, where a thumb or a
mouse lands first; the quiet actions (Hold, Calibrate) are right-aligned and visually lighter.

**The inspector is on the right, the cards on the left**, following the mac/iOS convention of content
left, detail right, so the selected card and its calibration steps are side by side.

## Psychology that shaped it

*Recognition over recall.* The keys that move a joint are printed on its card. Help is one keypress
away and lists only the eight keys that matter. Nobody has to remember anything between sessions.

*Progressive disclosure.* The first screen shows two steps and one button. Numbering servos lives
under a collapsed header because most people do it once. Clearing a calibration lives under *More*.
The leader arm has its own tab. The common path is short; the rare paths exist but do not clutter.

*Feedback within a glance.* Every action produces a sentence on the status line at the bottom, in the
operator's words ("Found 6 servos: 1, 2, 3, 4, 5, 6", "Servo 3 zeroed: now reads 0.0°"). A problem
gets a red *Problem* capsule in the same place. The log tab is there, but nobody has to open it.

*A sense of progress (the Zeigarnik effect, used kindly).* Calibration shows "2 of 6 joints
calibrated" with a bar, and each step is a numbered circle that turns into a green tick. People finish
things that show them finishing. The *Next* capsule marks the one step to do now, so there is never a
question of where to click.

*Nothing to do before the first thing to do.* The board is found, pinged and connected by itself, in
either order of plugging in and opening the program; a bare board is watched until a servo appears;
an unplugged board is waited for. The one thing the operating system can put in the way — Linux's
serial-port permission — is recognised by its message and fixed by one button, with the manual command
beside it for people who prefer to see what is done.

*Error prevention before error messages.* Keys never drive the arm while a text field has focus. The
stop key works whatever sheet or tab is open. Keyboard focus is never left on a button — after a Tab or
an arrow the toolkit would otherwise hand Space to that button instead of to the stop. A held key is
let go the moment the window loses the keyboard (another window clicked) or stops confirming it (a
watchdog in the control loop, 300 ms). A joint that stops answering drops out of the jog by itself.
The stop holds rather than releases, because a released arm falls — and so do closing the program and
disconnecting. Home moves only calibrated joints. Limits live in the servo, so even another program
cannot drive it past them. The program believes the servo over itself: torque is re-read twice a
second, so a servo that rebooted is shown Free rather than driven as if it were holding.

*Asking before anything that cannot be undone, in one sentence.* Removing a joint, clearing a
calibration, letting go of every servo, and renumbering a servo each open a sheet whose body says
exactly what will happen and whose dangerous button is the only red one. Escape cancels.

*Calm by default.* Low-saturation greys, one accent, no decoration. The screen is quiet so that the
three things that matter — the red stop, the orange "needs you", the blue "next" — are the only things
that are loud.

*A small first impression.* The loading screen gives the program a face (the servo-horn mark with a
sweeping needle) for the second it takes to find the board, then gets out of the way. The same mark is
in the title bar and the window icon, so the program is recognisable in a taskbar full of others.

## What was deliberately not done

No sliders for position: a slider commands an absolute angle, so touching it makes the joint jump.
Holding a key or a button is a rate, which is how a hand on a joystick works.

No modal "are you sure?" on ordinary actions: only the four that cannot be undone ask.

No icons without words. Icons are fast for people who already know them and slow for everyone else.

No sound. A bench is loud, and a beep that cannot be heard is a lie.

## Known limits of the design

Screen-reader support is not enabled (egui's `accesskit` feature); turning it on is a Cargo change.
Touch works for buttons but not for hold-to-move on some touch screens that send no "button held"
events. The window is fixed, so there is no narrow layout to break. On a screen too small for 1280 × 800 the
whole window is scaled down once, at start, by the least that makes it fit, so the layout is the same,
only smaller.

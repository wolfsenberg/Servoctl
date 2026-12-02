//! The engine, tested against the simulated arm in simulated time: a second of arm takes a
//! millisecond of test, and every run gives the same answer.

use super::*;
use crate::calib::*;

/// A controller on a simulated bus with six follower servos (1-6), calibrated to the full turn, and,
/// when asked, six leader servos (7-12) on the same bus.
fn arm(with_leader: bool) -> (Controller, Sender<Command>) {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut config = ArmConfig::default();
    for id in 1..=6 {
        config.add_servo(id);
        let cal = config.find_mut(id).unwrap();
        cal.calibrated = true;
        cal.zero_offset = Some(0);
    }
    if with_leader {
        let leader = config.ensure_leader();
        for (i, pair) in leader.pairs.iter_mut().enumerate() {
            pair.leader.id = 7 + i as u8;
            pair.leader.calibrated = true;
            pair.mode = PairMode::Degrees;
        }
    }
    let shared = Arc::new(Mutex::new(Shared::default()));
    let mut c = Controller::new(shared, rx, tx.clone(), config, true);
    c.handle(Command::Connect { port: None }).unwrap();
    run(&mut c, 0.05);
    (c, tx)
}

/// Let `seconds` pass, a tick at a time, acting on whatever commands have been sent.
fn run(c: &mut Controller, seconds: f32) {
    for _ in 0..(seconds / TICK_S).round() as usize {
        while let Ok(cmd) = c.rx.try_recv() {
            if let Err(e) = c.handle(cmd) {
                c.log(&e.to_string(), true);
            }
        }
        c.tick(TICK_S).unwrap();
    }
}

fn sim(c: &mut Controller) -> &mut SimBus {
    c.bus.as_mut().unwrap().sim().unwrap()
}

fn pos(c: &Controller, id: u8) -> i32 {
    c.views.iter().find(|v| v.id == id).unwrap().position
}

#[allow(dead_code)]
fn show(c: &Controller) {
    let s = c.shared.lock().unwrap();
    for l in s.log.iter() {
        println!("{} {}", if l.error { "!" } else { " " }, l.text);
    }
    if let Some(h) = &c.health {
        for l in &h.lines {
            println!("  {:?} {}: {}", l.verdict, l.name, l.text);
        }
    }
}

fn said(c: &Controller, what: &str) -> bool {
    let s = c.shared.lock().unwrap();
    s.log.iter().any(|l| l.text.contains(what))
}

/// Positions of one joint, one per tick.
fn trace(c: &mut Controller, id: u8, seconds: f32) -> Vec<i32> {
    (0..(seconds / TICK_S).round() as usize)
        .map(|_| {
            run(c, TICK_S);
            pos(c, id)
        })
        .collect()
}

fn held(with_leader: bool) -> (Controller, Sender<Command>) {
    let (mut c, tx) = arm(with_leader);
    tx.send(Command::HoldAll).unwrap();
    run(&mut c, 0.2);
    (c, tx)
}

// -- driving ------------------------------------------------------------------------------

#[test]
fn a_key_is_on_the_wire_at_once_and_the_joint_follows_at_the_asked_speed() {
    let (mut c, tx) = held(false);
    let start = pos(&c, 2);
    c.handle(Command::Jog {
        id: 2,
        direction: 1,
    })
    .unwrap();
    // Before any tick: the servo already has a new goal.
    let goal = decode_position(sim(&mut c).read_u16(2, REG_GOAL_POSITION).unwrap());
    assert!(
        goal > start,
        "the goal moved the moment the key was handled"
    );
    let up = trace(&mut c, 2, 0.5);
    assert!(
        up[2] > start,
        "it is moving within three hundredths of a second"
    );
    // Steady: over each 50 ms of the cruise it covers what 120 °/s says, within 10 %.
    let rate = counts(SPEEDS_DEG_S[1]);
    for w in up[25..].windows(6) {
        let speed = (w[5] - w[0]) as f32 / (5.0 * TICK_S);
        assert!(
            (speed - rate).abs() <= rate * 0.1,
            "cruising at {speed:.0}, wanted {rate:.0}"
        );
    }
    tx.send(Command::Jog {
        id: 2,
        direction: 0,
    })
    .unwrap();
    let released_at = *up.last().unwrap();
    let down = trace(&mut c, 2, 0.6);
    let end = *down.last().unwrap();
    let furthest = *down.iter().max().unwrap();
    assert!(
        deg((end - released_at) as f32) < 5.0,
        "stops within 5°: {}",
        end - released_at
    );
    assert!(
        furthest - end <= 8,
        "and does not run past and come back: {}",
        furthest - end
    );
    assert_eq!(
        down[down.len() - 10..].iter().min(),
        down[down.len() - 10..].iter().max(),
        "then stands still"
    );
}

#[test]
fn speeds_are_what_they_say_and_shift_is_a_quarter() {
    let mut measured = Vec::new();
    for (index, fine) in [(0, false), (1, false), (1, true)] {
        let (mut c, tx) = held(false);
        tx.send(Command::SetSpeed(index)).unwrap();
        tx.send(Command::SetFine(fine)).unwrap();
        tx.send(Command::Jog {
            id: 3,
            direction: -1,
        })
        .unwrap();
        run(&mut c, 0.4);
        let a = pos(&c, 3);
        run(&mut c, 0.5);
        measured.push(deg((a - pos(&c, 3)) as f32) / 0.5);
    }
    assert!((measured[0] - 30.0).abs() < 3.0, "slow: {}", measured[0]);
    assert!((measured[1] - 120.0).abs() < 8.0, "medium: {}", measured[1]);
    assert!(
        (measured[2] - 30.0).abs() < 3.0,
        "medium with Shift: {}",
        measured[2]
    );
}

#[test]
fn asked_for_more_than_a_five_volt_servo_has_it_goes_as_fast_as_it_can_and_still_stops_cleanly() {
    let (mut c, tx) = arm(false);
    for id in 1..=6 {
        sim(&mut c).servo(id).volts = 5.1;
    }
    tx.send(Command::HoldAll).unwrap();
    tx.send(Command::SetSpeed(2)).unwrap();
    run(&mut c, 0.2);
    tx.send(Command::Jog {
        id: 1,
        direction: 1,
    })
    .unwrap();
    run(&mut c, 0.5);
    let a = pos(&c, 1);
    run(&mut c, 0.3);
    let speed = deg((pos(&c, 1) - a) as f32) / 0.3;
    assert!(
        speed > 140.0 && speed < 215.0,
        "flat out on 5 V is under 240 °/s: {speed:.0}"
    );
    let ahead = c.joints[&1].axis.pos - pos(&c, 1) as f32;
    assert!(
        ahead <= counts(LEAD_DEG) + 1.0,
        "the setpoint is not allowed to run away: {ahead}"
    );
    tx.send(Command::Jog {
        id: 1,
        direction: 0,
    })
    .unwrap();
    let released_at = pos(&c, 1);
    let down = trace(&mut c, 1, 0.6);
    let end = *down.last().unwrap();
    assert!(
        deg((end - released_at) as f32) < 9.0,
        "stops in a few degrees: {}",
        end - released_at
    );
    assert!(
        down.iter().max().unwrap() - end <= 10,
        "without coming back"
    );
}

#[test]
fn a_blocked_joint_is_noticed_and_asks_for_nothing_more_when_let_go() {
    let (mut c, tx) = held(false);
    let start = sim(&mut c).servo(4).shaft;
    sim(&mut c).servo(4).stops = Some((start - 2000.0, start + 100.0));
    tx.send(Command::Jog {
        id: 4,
        direction: 1,
    })
    .unwrap();
    run(&mut c, 1.5);
    assert!(
        (pos(&c, 4) as f32 - (start + 100.0)).abs() <= 2.0,
        "it is against the stop"
    );
    let ahead = c.joints[&4].axis.pos - pos(&c, 4) as f32;
    assert!(
        ahead <= counts(LEAD_DEG) + 1.0,
        "pushing, but not winding up: {ahead}"
    );
    assert!(said(&c, "is not moving"), "and the operator is told");
    tx.send(Command::Jog {
        id: 4,
        direction: 0,
    })
    .unwrap();
    run(&mut c, 0.3);
    let ahead = c.joints[&4].axis.pos - pos(&c, 4) as f32;
    assert!(ahead.abs() <= 8.0, "let go, it stops pushing: {ahead}");
}

#[test]
fn a_loaded_joint_is_brought_onto_its_target() {
    let (mut c, tx) = arm(false);
    sim(&mut c).servo(3).load = 0.3;
    tx.send(Command::HoldAll).unwrap();
    tx.send(Command::Jog {
        id: 3,
        direction: 1,
    })
    .unwrap();
    run(&mut c, 0.5);
    tx.send(Command::Jog {
        id: 3,
        direction: 0,
    })
    .unwrap();
    run(&mut c, 0.25);
    let short = c.joints[&3].axis.pos - pos(&c, 3) as f32;
    assert!(
        short >= 3.0,
        "the servo alone stands short under load: {short}"
    );
    run(&mut c, 2.0);
    let short = c.joints[&3].axis.pos - pos(&c, 3) as f32;
    assert!(short.abs() <= 2.0, "the trim closes the gap: {short}");
    // Switched off, the gap is left as the servo leaves it.
    let mut config = c.config.clone();
    config.precise_hold = false;
    tx.send(Command::SetConfig(config)).unwrap();
    tx.send(Command::Torque { id: 3, on: false }).unwrap();
    tx.send(Command::Torque { id: 3, on: true }).unwrap();
    tx.send(Command::Jog {
        id: 3,
        direction: 1,
    })
    .unwrap();
    run(&mut c, 0.3);
    tx.send(Command::Jog {
        id: 3,
        direction: 0,
    })
    .unwrap();
    run(&mut c, 2.0);
    assert!(c.joints[&3].axis.pos - pos(&c, 3) as f32 >= 3.0);
}

#[test]
fn it_slows_into_a_limit_and_stops_on_it() {
    let (mut c, tx) = held(false);
    let start = pos(&c, 5);
    c.config.find_mut(5).unwrap().max_counts = start + 300;
    tx.send(Command::SetSpeed(2)).unwrap();
    tx.send(Command::Jog {
        id: 5,
        direction: 1,
    })
    .unwrap();
    let path = trace(&mut c, 5, 1.5);
    assert!(
        *path.iter().max().unwrap() <= start + 300 + 6,
        "never past the limit"
    );
    assert!(
        (path.last().unwrap() - (start + 300)).abs() <= 4,
        "and it ends on it"
    );
}

#[test]
fn the_stop_halts_what_moves_and_leaves_alone_what_stands() {
    let (mut c, tx) = held(false);
    tx.send(Command::SetSpeed(2)).unwrap();
    tx.send(Command::Jog {
        id: 1,
        direction: 1,
    })
    .unwrap();
    run(&mut c, 0.4);
    let parked_goal = c.joints[&6].sent;
    let at = pos(&c, 1);
    tx.send(Command::Estop(true)).unwrap();
    run(&mut c, 0.5);
    assert!(c.estop);
    assert!(
        deg((pos(&c, 1) - at) as f32).abs() < 9.0,
        "a hard stop: {}",
        pos(&c, 1) - at
    );
    assert_eq!(
        c.joints[&6].sent, parked_goal,
        "a joint that was standing is not touched"
    );
    let still = pos(&c, 1);
    tx.send(Command::Jog {
        id: 1,
        direction: 1,
    })
    .unwrap();
    tx.send(Command::GoRest).unwrap();
    run(&mut c, 0.5);
    assert_eq!(pos(&c, 1), still, "nothing moves while stopped");
    tx.send(Command::Jog {
        id: 1,
        direction: 0,
    })
    .unwrap();
    tx.send(Command::Estop(false)).unwrap();
    run(&mut c, 0.3);
    assert_eq!(pos(&c, 1), still, "and nothing moves by itself on resuming");
}

#[test]
fn keys_nobody_confirms_are_let_go() {
    let (mut c, tx) = held(false);
    tx.send(Command::Jog {
        id: 2,
        direction: 1,
    })
    .unwrap();
    run(&mut c, 0.2);
    c.run_watchdog();
    assert!(c.jog_keys.is_empty() == false, "confirmed a moment ago");
    run(&mut c, 0.5);
    c.run_watchdog();
    assert!(
        c.jog_keys.is_empty(),
        "the window went away: the key is let go"
    );
    run(&mut c, 0.4);
    let at = pos(&c, 2);
    run(&mut c, 0.3);
    assert_eq!(pos(&c, 2), at);
}

#[test]
fn rest_is_one_click_arrives_together_and_holds_nothing_up() {
    let (mut c, tx) = held(false);
    let rest: Vec<i32> = (1..=6u8).map(|id| pos(&c, id)).collect();
    tx.send(Command::SaveRestPose).unwrap();
    // Away from rest: three joints, different distances.
    for (id, direction, seconds) in [(1u8, 1i8, 0.8f32), (2, -1, 0.5), (3, 1, 0.3)] {
        tx.send(Command::Jog { id, direction }).unwrap();
        run(&mut c, seconds);
        tx.send(Command::Jog { id, direction: 0 }).unwrap();
        run(&mut c, 0.3);
    }
    tx.send(Command::GoRest).unwrap();
    run(&mut c, 0.1);
    assert!(c.resting.is_some());
    // A key works while it is on its way, and that joint belongs to the key.
    tx.send(Command::Jog {
        id: 6,
        direction: 1,
    })
    .unwrap();
    run(&mut c, 0.3);
    tx.send(Command::Jog {
        id: 6,
        direction: 0,
    })
    .unwrap();
    assert!(
        pos(&c, 6) > rest[5] + 100,
        "the key moved its joint meanwhile"
    );
    let mut arrivals = Vec::new();
    let mut t = 0.4;
    while c.resting.is_some() && t < 6.0 {
        run(&mut c, 0.05);
        t += 0.05;
        for id in 1..=3u8 {
            if (pos(&c, id) - rest[id as usize - 1]).abs() <= 12
                && !arrivals.iter().any(|a: &(u8, f32)| a.0 == id)
            {
                arrivals.push((id, t));
            }
        }
    }
    assert!(c.resting.is_none(), "it finishes");
    assert!(said(&c, "At rest."));
    for id in 1..=3u8 {
        assert!(
            (pos(&c, id) - rest[id as usize - 1]).abs() <= 4,
            "joint {id} is at rest"
        );
    }
    let times: Vec<f32> = arrivals.iter().map(|a| a.1).collect();
    let spread =
        times.iter().cloned().fold(0.0, f32::max) - times.iter().cloned().fold(9.0, f32::min);
    assert!(spread <= 0.25, "they arrive together: {times:?}");
}

#[test]
fn rest_names_a_joint_that_cannot_get_there() {
    let (mut c, tx) = held(false);
    tx.send(Command::SaveRestPose).unwrap();
    tx.send(Command::Jog {
        id: 2,
        direction: 1,
    })
    .unwrap();
    run(&mut c, 0.6);
    tx.send(Command::Jog {
        id: 2,
        direction: 0,
    })
    .unwrap();
    run(&mut c, 0.3);
    let here = sim(&mut c).servo(2).shaft;
    sim(&mut c).servo(2).stops = Some((here - 100.0, here + 100.0));
    tx.send(Command::GoRest).unwrap();
    run(&mut c, 4.0);
    assert!(c.resting.is_none(), "it does not wait for ever");
    assert!(said(&c, "short of its rest pose"));
    tx.send(Command::Jog {
        id: 1,
        direction: 1,
    })
    .unwrap();
    run(&mut c, 0.2);
    assert!(
        c.view(1).unwrap().speed > 500.0,
        "and the keys work straight afterwards"
    );
}

#[test]
fn home_is_hold_to_move_and_leaves_uncalibrated_joints_alone() {
    let (mut c, tx) = held(false);
    c.config.find_mut(4).unwrap().calibrated = false;
    let four = pos(&c, 4);
    tx.send(Command::SetSpeed(0)).unwrap();
    tx.send(Command::Home(true)).unwrap();
    run(&mut c, 0.2);
    tx.send(Command::Home(false)).unwrap();
    run(&mut c, 0.5);
    let part = pos(&c, 1);
    assert!(
        part > 1898 + 20 && part < CENTRE - 20,
        "letting go stops it on the way: {part}"
    );
    tx.send(Command::SetSpeed(1)).unwrap();
    tx.send(Command::Home(true)).unwrap();
    run(&mut c, 2.0);
    for id in [1u8, 2, 3, 5, 6] {
        assert!(
            (pos(&c, id) - CENTRE).abs() <= 4,
            "joint {id} is at zero: {}",
            pos(&c, id)
        );
    }
    assert_eq!(pos(&c, 4), four);
}

#[test]
fn the_follower_goes_where_the_leader_is() {
    let (mut c, tx) = held(true);
    tx.send(Command::SetMode(Mode::Teleop)).unwrap();
    run(&mut c, 0.1);
    let target = CENTRE + 400;
    sim(&mut c).move_by_hand(8, target as f32);
    run(&mut c, 2.0);
    assert!(
        (pos(&c, 2) - target).abs() <= 6,
        "follower joint 2 is where leader joint 2 is: {}",
        pos(&c, 2)
    );
    // The leader keeps moving: the follower keeps up, a little behind.
    for step in 0..100 {
        sim(&mut c).move_by_hand(8, target as f32 - step as f32 * 6.0);
        run(&mut c, TICK_S);
    }
    let lag = (pos(&c, 2) - (target - 594)).abs();
    assert!(
        lag <= 60,
        "it follows a moving leader closely: {lag} counts behind"
    );
}

#[test]
fn a_nudge_goes_out_and_comes_back_without_holding_anything_up() {
    let (mut c, tx) = held(false);
    let start = pos(&c, 1);
    tx.send(Command::Nudge(1)).unwrap();
    run(&mut c, 0.3);
    assert!(pos(&c, 1) > start + 30, "out: {}", pos(&c, 1) - start);
    tx.send(Command::Jog {
        id: 2,
        direction: 1,
    })
    .unwrap();
    run(&mut c, 0.7);
    tx.send(Command::Jog {
        id: 2,
        direction: 0,
    })
    .unwrap();
    assert!((pos(&c, 1) - start).abs() <= 3, "and back");
    assert!(pos(&c, 2) > 2000, "another joint moved meanwhile");
}

// -- faults --------------------------------------------------------------------------------

#[test]
fn a_servo_that_cuts_out_is_held_again_but_not_for_ever() {
    let (mut c, _tx) = held(false);
    for round in 0..4 {
        sim(&mut c).write(3, REG_TORQUE_ENABLE, &[0]).unwrap();
        run(&mut c, 1.2);
        let on = sim(&mut c).read_u8(3, REG_TORQUE_ENABLE).unwrap() == 1;
        assert_eq!(on, round < RECOVERIES_PER_MINUTE, "round {round}");
    }
    assert!(said(&c, "It is left free"));
}

#[test]
fn a_tripped_protection_is_reset_by_itself() {
    let (mut c, _tx) = held(false);
    sim(&mut c).servo(2).fault = 0x20;
    run(&mut c, 2.5);
    assert_eq!(sim(&mut c).servo(2).fault, 0, "its power was cycled");
    assert!(c.holding(2), "and it is holding again");
}

#[test]
fn a_servo_reading_off_its_scale_is_not_driven() {
    let (mut c, tx) = arm(false);
    // A zero left in the servo by something else, which does not suit where the horn is.
    sim(&mut c).move_by_hand(5, 300.0);
    sim(&mut c).write(5, REG_LOCK, &[0]).unwrap();
    let raw = encode_offset(1500).unwrap();
    sim(&mut c)
        .write(5, REG_HOMING_OFFSET, &word_bytes(raw))
        .unwrap();
    run(&mut c, 0.1);
    assert_eq!(
        pos(&c, 5),
        -1200,
        "it reads below zero, and is understood to"
    );
    assert!(said(&c, "off the servo's scale"));
    tx.send(Command::Jog {
        id: 5,
        direction: 1,
    })
    .unwrap();
    run(&mut c, 0.3);
    assert!(
        !c.holding(5),
        "it is not powered and sent to a goal that means nothing"
    );
    assert!((sim(&mut c).servo(5).shaft - 300.0).abs() < 1.0);
}

#[test]
fn the_check_repairs_what_it_can_and_names_what_it_cannot() {
    let (mut c, tx) = held(false);
    tx.send(Command::ReleaseAll).unwrap();
    run(&mut c, 0.1);
    // Joint 2: left in wheel mode by something else. Joint 4: seized. Joint 6: unplugged.
    sim(&mut c).write(2, REG_LOCK, &[0]).unwrap();
    sim(&mut c).write(2, REG_OPERATING_MODE, &[1]).unwrap();
    sim(&mut c).write(2, REG_LOCK, &[1]).unwrap();
    sim(&mut c).servo(4).jammed = true;
    sim(&mut c).servo(6).id = 99;
    run(&mut c, 1.2);
    tx.send(Command::Doctor(None)).unwrap();
    run(&mut c, 12.0);
    let report = c.health.clone().unwrap();
    assert!(!report.running && report.lines.len() == 6);
    let line = |id: u8| report.lines.iter().find(|l| l.id == id).unwrap().clone();
    assert_eq!(line(1).verdict, Verdict::Good);
    assert_eq!(line(2).verdict, Verdict::Fixed, "{}", line(2).text);
    assert!(line(2).text.contains("wrong mode"));
    assert_eq!(line(4).verdict, Verdict::NeedsYou);
    assert!(line(4).text.contains("did not move"));
    assert_eq!(line(6).verdict, Verdict::NeedsYou);
    assert!(line(6).text.contains("not answering"));
    assert_eq!(sim(&mut c).read_u8(2, REG_OPERATING_MODE).unwrap(), 0);
    assert!(!c.holding(1), "joints found free are left free");
}

#[test]
fn an_arm_already_holding_is_taken_over_where_it_stands() {
    let (mut c, tx) = held(false);
    tx.send(Command::Jog {
        id: 1,
        direction: 1,
    })
    .unwrap();
    run(&mut c, 0.5);
    tx.send(Command::Jog {
        id: 1,
        direction: 0,
    })
    .unwrap();
    run(&mut c, 0.5);
    let before: Vec<i32> = (1..=6u8).map(|id| pos(&c, id)).collect();
    // The program is closed and opened again: the servos kept holding all the while.
    let bus = c.bus.take();
    let (tx2, rx2) = std::sync::mpsc::channel();
    let mut again = Controller::new(
        Arc::new(Mutex::new(Shared::default())),
        rx2,
        tx2,
        c.config.clone(),
        true,
    );
    again.bus = bus;
    again.after_connect();
    run(&mut again, 1.0);
    for id in 1..=6u8 {
        assert!(again.holding(id), "joint {id} is still held");
        assert!(
            (pos(&again, id) - before[id as usize - 1]).abs() <= 2,
            "and has not moved"
        );
    }
}

// -- calibration ---------------------------------------------------------------------------

/// Six joints nobody has calibrated, named as an SO-101's are, with end stops of every kind, on a
/// 5 V supply, with weight on two of them. Stops are in encoder counts.
fn uncalibrated(stops: [Option<(f32, f32)>; 6]) -> (Controller, Sender<Command>) {
    let (mut c, tx) = arm(false);
    for (i, id) in (1..=6u8).enumerate() {
        let cal = c.config.find_mut(id).unwrap();
        *cal = ServoCal::new(id, DEFAULT_NAMES[i]);
        let s = sim(&mut c).servo(id);
        s.stops = stops[i];
        s.volts = 5.1;
    }
    sim(&mut c).servo(2).load = 0.12;
    sim(&mut c).servo(3).load = -0.08;
    run(&mut c, 0.1);
    // As on connecting to an arm nobody has calibrated: where it rests is its 0°.
    for id in 1..=6u8 {
        c.default_zero(id);
    }
    (c, tx)
}

/// Rest poses are 1898, 1958, 2018, 2078, 2138, 2198 in encoder counts.
const STOPS: [Option<(f32, f32)>; 6] = [
    Some((700.0, 3300.0)),  // rests in the middle
    Some((1940.0, 4050.0)), // rests on its low end
    Some((150.0, 2040.0)),  // rests on its high end
    Some((1000.0, 3160.0)),
    None, // turns all the way round
    Some((2180.0, 3350.0)),
];

fn finish_autocal(c: &mut Controller) {
    run(c, 0.05);
    let mut t = 0.0;
    while matches!(c.program, Program::AutoCal(_)) {
        assert!(
            t < 400.0,
            "it finishes: stuck on {:?}",
            c.health.as_ref().map(|h| h.checking.clone())
        );
        run(c, 0.1);
        c.touch_keys();
        t += 0.1;
    }
    run(c, 1.0);
}

#[test]
fn the_arm_calibrates_itself_from_rest() {
    let (mut c, tx) = uncalibrated(STOPS);
    let rest: Vec<f32> = (1..=6u8).map(|id| sim(&mut c).servo(id).shaft).collect();
    tx.send(Command::SelfCalibrate).unwrap();
    run(&mut c, 0.05);
    assert!(matches!(c.program, Program::AutoCal(_)));
    assert!(
        c.handle(Command::GoRest).is_err(),
        "nothing else is taken while it runs"
    );
    let mut moving_at_once = 0;
    let mut t = 0.0;
    while matches!(c.program, Program::AutoCal(_)) {
        assert!(
            t < 400.0,
            "stuck on {:?}",
            c.health.as_ref().map(|h| h.checking.clone())
        );
        run(&mut c, 0.1);
        c.touch_keys();
        t += 0.1;
        let moving = (1..=6u8)
            .filter(|id| sim(&mut c).servo(*id).speed.abs() > 80.0)
            .count();
        moving_at_once = moving_at_once.max(moving);
        for id in 1..=6u8 {
            let reading = sim(&mut c).servo(id).reading();
            assert!(
                (0..=POSITION_MAX).contains(&reading),
                "joint {id} never reads off the scale: {reading}"
            );
        }
    }
    run(&mut c, 1.0);
    assert_eq!(moving_at_once, 1, "one joint at a time");
    assert!(t < 150.0, "in a couple of minutes: {t:.0} s");
    let report = c.health.clone().unwrap();
    assert!(
        !report.running && report.lines.len() == 6,
        "{:?}",
        report.lines
    );
    let margin = degrees_as_counts(LIMIT_MARGIN_DEG);
    for (i, id) in (1..=6u8).enumerate() {
        let cal = c.config.find(id).unwrap().clone();
        let line = report.lines.iter().find(|l| l.id == id).unwrap();
        assert_eq!(line.verdict, Verdict::Good, "{}: {}", cal.name, line.text);
        assert!(cal.calibrated, "{} is calibrated", cal.name);
        let offset = sim(&mut c).servo(id).offset();
        assert_eq!(
            cal.zero_offset,
            Some(offset),
            "servo and file agree on the zero"
        );
        let stored = (
            sim(&mut c).read_u16(id, REG_MIN_POSITION).unwrap() as i32,
            sim(&mut c).read_u16(id, REG_MAX_POSITION).unwrap() as i32,
        );
        assert_eq!(
            stored,
            (cal.min_counts, cal.max_counts),
            "and on the travel"
        );
        assert_eq!(
            sim(&mut c).read_u16(id, REG_TORQUE_LIMIT).unwrap(),
            FULL_TORQUE
        );
        assert!(c.holding(id));
        // In encoder counts, to compare with where the stops really are.
        let (lo, hi) = (cal.min_counts + offset, cal.max_counts + offset);
        match STOPS[i] {
            Some((a, b)) => {
                assert!(
                    (lo - (a as i32 + margin)).abs() <= 8,
                    "{}: low limit {lo} for a stop at {a}",
                    cal.name
                );
                assert!(
                    (hi - (b as i32 - margin)).abs() <= 8,
                    "{}: high limit {hi} for a stop at {b}",
                    cal.name
                );
                assert!(
                    ((cal.min_counts + cal.max_counts) / 2 - CENTRE).abs() <= 2,
                    "0° is the middle of its travel"
                );
            }
            None => {
                assert!(
                    lo <= 40 && hi >= 4055,
                    "{} may use nearly the whole turn: {lo}..{hi}",
                    cal.name
                );
                assert!(line.text.contains("all the way round"), "{}", line.text);
            }
        }
        // Rest is where it started, or just inside the travel when it started on an end.
        let rest_encoder = cal.rest_counts.unwrap() + offset;
        let expected = (rest[i] as i32).clamp(lo, hi);
        assert!(
            (rest_encoder - expected).abs() <= 6,
            "{} rests at {rest_encoder}, started at {}",
            cal.name,
            rest[i]
        );
        assert!(
            (sim(&mut c).servo(id).shaft - expected as f32).abs() <= 12.0,
            "and it is back there"
        );
    }
    // And the arm is usable straight away: Rest, and a jog that stops at the new limit.
    tx.send(Command::SetSpeed(2)).unwrap();
    tx.send(Command::Jog {
        id: 1,
        direction: 1,
    })
    .unwrap();
    run(&mut c, 6.0);
    assert!(
        sim(&mut c).servo(1).shaft < 3300.0 - 10.0,
        "the jog stops short of the stop"
    );
    assert!(sim(&mut c).servo(1).shaft > 3300.0 - 60.0);
}

#[test]
fn a_joint_stopped_early_is_not_given_a_travel_that_is_wrong() {
    // The shoulder lift comes down on the table after 70°, where the joint has about 200°.
    let mut stops = STOPS;
    stops[1] = Some((1940.0, 1940.0 + 800.0));
    // The gripper is jammed where it rests.
    stops[5] = Some((2190.0, 2210.0));
    let (mut c, tx) = uncalibrated(stops);
    tx.send(Command::SelfCalibrate).unwrap();
    finish_autocal(&mut c);
    let report = c.health.clone().unwrap();
    let line = |id: u8| report.lines.iter().find(|l| l.id == id).unwrap().clone();
    assert_eq!(line(2).verdict, Verdict::NeedsYou);
    assert!(
        line(2).text.contains("about 200°") && line(2).text.contains("by hand"),
        "{}",
        line(2).text
    );
    assert!(
        !c.config.find(2).unwrap().calibrated,
        "nothing was stored for it"
    );
    assert_eq!(line(6).verdict, Verdict::NeedsYou);
    assert!(line(6).text.contains("moved only"), "{}", line(6).text);
    for id in [1u8, 3, 4, 5] {
        assert!(c.config.find(id).unwrap().calibrated, "the others are done");
    }
    assert!(said(&c, "2 need you"));
    // Those two are then done by hand, and only those two are let go.
    tx.send(Command::ZeroUncalibrated).unwrap();
    run(&mut c, 0.2);
    assert!(c.holding(1) && !c.holding(2) && !c.holding(6));
    for step in 0..=80 {
        sim(&mut c).move_by_hand(2, 1940.0 + step as f32 * 10.0);
        run(&mut c, 0.02);
    }
    tx.send(Command::SaveAllLimits).unwrap();
    run(&mut c, 0.2);
    let cal = c.config.find(2).unwrap().clone();
    assert!(cal.calibrated);
    assert!(
        (cal.max_counts - cal.min_counts - (800 - 46)).abs() <= 4,
        "{}..{}",
        cal.min_counts,
        cal.max_counts
    );
    assert!(
        !c.config.find(6).unwrap().calibrated,
        "the one nobody moved is left for later"
    );
}

#[test]
fn self_calibration_goes_to_the_saved_rest_first_and_space_stops_it() {
    let (mut c, tx) = uncalibrated(STOPS);
    tx.send(Command::SelfCalibrate).unwrap();
    finish_autocal(&mut c);
    let rest: Vec<i32> = (1..=6u8).map(|id| pos(&c, id)).collect();
    // The arm is somewhere else when the button is pressed again.
    tx.send(Command::Jog {
        id: 1,
        direction: 1,
    })
    .unwrap();
    run(&mut c, 1.0);
    tx.send(Command::Jog {
        id: 1,
        direction: 0,
    })
    .unwrap();
    run(&mut c, 0.5);
    assert!((pos(&c, 1) - rest[0]).abs() > 500);
    tx.send(Command::SelfCalibrate).unwrap();
    run(&mut c, 0.1);
    assert!(c.is_resting(), "rest comes first");
    let mut t = 0.0;
    while c.is_resting() {
        assert!(t < 10.0);
        run(&mut c, 0.05);
        c.touch_keys();
        t += 0.05;
    }
    assert!(
        (pos(&c, 1) - rest[0]).abs() <= 12,
        "it is at rest before any joint is measured"
    );
    for _ in 0..20 {
        run(&mut c, 0.1);
        c.touch_keys();
    }
    assert_eq!(
        sim(&mut c).read_u16(1, REG_TORQUE_LIMIT).unwrap(),
        cal_torque(5.1),
        "it feels for its ends gently"
    );
    assert!(
        !c.config.find(1).unwrap().calibrated,
        "the joint under way is not calibrated until it is done"
    );
    tx.send(Command::Estop(true)).unwrap();
    run(&mut c, 0.5);
    assert!(matches!(c.program, Program::None) && c.estop);
    let at = pos(&c, 1);
    run(&mut c, 0.5);
    assert_eq!(pos(&c, 1), at, "nothing moves after the stop");
    assert_eq!(
        sim(&mut c).read_u16(1, REG_TORQUE_LIMIT).unwrap(),
        FULL_TORQUE
    );
    let report = c.health.clone().unwrap();
    assert!(!report.running);
    assert!(report
        .lines
        .iter()
        .any(|l| l.id == 1 && l.verdict == Verdict::NeedsYou));
    let in_servo = sim(&mut c).servo(1).offset();
    assert_eq!(
        c.config.find(1).unwrap().zero_offset,
        Some(in_servo),
        "file and servo agree"
    );
    assert!(
        c.config.find(3).unwrap().calibrated,
        "the others keep what they had"
    );
    // Rest still brings the interrupted joint back to where it started.
    tx.send(Command::Estop(false)).unwrap();
    tx.send(Command::GoRest).unwrap();
    run(&mut c, 5.0);
    assert!(
        (sim(&mut c).servo(1).shaft - 1898.0).abs() <= 14.0,
        "{}",
        sim(&mut c).servo(1).shaft
    );
}

#[test]
fn self_calibration_measures_nothing_unless_the_arm_got_to_rest() {
    let (mut c, tx) = held(false);
    let here = sim(&mut c).servo(2).shaft;
    sim(&mut c).servo(2).stops = Some((here - 100.0, here + 100.0));
    c.config.find_mut(2).unwrap().rest_counts = Some(here as i32 + 600);
    tx.send(Command::SelfCalibrate).unwrap();
    finish_autocal(&mut c);
    let report = c.health.clone().unwrap();
    assert_eq!(report.lines.len(), 1, "no joint was measured");
    assert!(report.lines[0].id == 2 && report.lines[0].text.contains("rest pose"));
    assert_eq!(
        c.config.find(1).unwrap().zero_offset,
        Some(0),
        "and nothing was changed"
    );
}

#[test]
fn self_calibration_cut_short_by_the_window_going_away_ends_at_rest() {
    let (mut c, tx) = uncalibrated(STOPS);
    let rest: Vec<f32> = (1..=6u8).map(|id| sim(&mut c).servo(id).shaft).collect();
    tx.send(Command::SelfCalibrate).unwrap();
    run(&mut c, 1.0);
    c.touch_keys();
    c.run_watchdog();
    assert!(
        matches!(c.program, Program::AutoCal(_)),
        "confirmed a moment ago: it carries on"
    );
    run(&mut c, 2.5);
    assert!(
        (sim(&mut c).servo(1).shaft - rest[0]).abs() > 100.0,
        "the first joint is well on its way to an end"
    );
    c.run_watchdog();
    assert!(
        matches!(c.program, Program::None),
        "nobody is there to stop it, so it stops itself"
    );
    assert!(c.is_resting(), "and it is not left half way");
    run(&mut c, 8.0);
    assert!(at_rest(&mut c, &rest), "it is back at rest");
    assert!(!c.is_resting());
    let at = pos(&c, 1);
    run(&mut c, 0.5);
    assert_eq!(pos(&c, 1), at, "and holding still");
}

#[test]
fn the_arm_is_calibrated_by_hand() {
    let (mut c, tx) = uncalibrated(STOPS);
    // Something else left an offset in joint 1.
    sim(&mut c).write(1, REG_LOCK, &[0]).unwrap();
    sim(&mut c)
        .write(
            1,
            REG_HOMING_OFFSET,
            &word_bytes(encode_offset(-900).unwrap()),
        )
        .unwrap();
    sim(&mut c).write(1, REG_LOCK, &[1]).unwrap();
    tx.send(Command::HoldAll).unwrap();
    run(&mut c, 0.2);
    tx.send(Command::ZeroAll).unwrap();
    run(&mut c, 0.2);
    for id in 1..=6u8 {
        assert!(!c.holding(id), "joint {id} is let go");
        assert_eq!(
            sim(&mut c).servo(id).offset(),
            0,
            "and measured in the servo's own frame"
        );
    }
    // A hand carries every joint to both its ends; the wrist roll is turned right round; the gripper
    // is left alone.
    for (i, id) in (1..=5u8).enumerate() {
        let (a, b) = STOPS[i].unwrap_or((-200.0, 4300.0));
        let from = sim(&mut c).servo(id).shaft;
        let path: Vec<f32> = (0..=60)
            .map(|k| from + (a - from) * k as f32 / 60.0)
            .chain((0..=120).map(|k| a + (b - a) * k as f32 / 120.0))
            .collect();
        for p in path {
            sim(&mut c).move_by_hand(id, p);
            run(&mut c, 0.01);
        }
    }
    tx.send(Command::SaveAllLimits).unwrap();
    run(&mut c, 0.3);
    let margin = degrees_as_counts(LIMIT_MARGIN_DEG);
    for (i, id) in (1..=4u8).enumerate() {
        let cal = c.config.find(id).unwrap().clone();
        let offset = sim(&mut c).servo(id).offset();
        let (a, b) = STOPS[i].unwrap();
        assert!(cal.calibrated, "{}", cal.name);
        assert!(
            (cal.min_counts + offset - (a as i32 + margin)).abs() <= 2,
            "{}",
            cal.name
        );
        assert!(
            (cal.max_counts + offset - (b as i32 - margin)).abs() <= 2,
            "{}",
            cal.name
        );
        assert!(((cal.min_counts + cal.max_counts) / 2 - CENTRE).abs() <= 1);
    }
    let roll = c.config.find(5).unwrap().clone();
    assert!(
        roll.calibrated && roll.max_counts - roll.min_counts > 4000,
        "turned right round: a joint without ends"
    );
    assert!(
        !c.config.find(6).unwrap().calibrated,
        "the one nobody moved is left for later"
    );
    assert!(c.sweeping.is_empty());
}

#[test]
fn a_horn_mounted_half_a_turn_off_is_said_so_not_stored_wrong() {
    let mut stops = STOPS;
    stops[0] = None; // shoulder pan: its travel crosses the end of the encoder's scale
    let (mut c, tx) = uncalibrated(stops);
    tx.send(Command::ZeroAll).unwrap();
    run(&mut c, 0.2);
    for k in 0..=100 {
        sim(&mut c).move_by_hand(1, 3600.0 + k as f32 * 10.0);
        run(&mut c, 0.01);
    }
    tx.send(Command::SaveAllLimits).unwrap();
    run(&mut c, 0.2);
    assert!(!c.config.find(1).unwrap().calibrated);
    assert!(said(&c, "half a turn off"));
}

#[test]
fn one_joint_can_be_given_a_zero_of_its_own_when_its_travel_allows() {
    let (mut c, tx) = uncalibrated(STOPS);
    tx.send(Command::SelfCalibrate).unwrap();
    finish_autocal(&mut c);
    // Joint 4: travel 1000..3160 in encoder counts, 2160 wide. A pose 300 counts above the middle
    // as zero keeps every reading on the scale.
    tx.send(Command::Torque { id: 4, on: false }).unwrap();
    run(&mut c, 0.1);
    sim(&mut c).move_by_hand(4, 2380.0);
    run(&mut c, 0.1);
    let before = c.config.find(4).unwrap().clone();
    tx.send(Command::SetZero(4)).unwrap();
    run(&mut c, 0.2);
    let cal = c.config.find(4).unwrap().clone();
    assert_eq!(pos(&c, 4), CENTRE, "the pose it is in reads 0°");
    assert_eq!(
        cal.max_counts - cal.min_counts,
        before.max_counts - before.min_counts,
        "its travel moved with it"
    );
    let offset = sim(&mut c).servo(4).offset();
    assert!(
        (cal.min_counts + offset - 1023).abs() <= 8,
        "and is still where the stops are"
    );
    assert!(cal.calibrated);
    // Joint 2 rests on its end, with 185° of travel above: that pose cannot be the zero.
    tx.send(Command::SetZero(2)).unwrap();
    run(&mut c, 0.2);
    assert!(said(&c, "cannot be its zero"));
    let in_servo = sim(&mut c).servo(2).offset();
    assert_eq!(c.config.find(2).unwrap().zero_offset, Some(in_servo));
    assert!(c.holding(2), "and it is holding again, as it was");
}

#[test]
fn a_servo_that_takes_no_notice_of_its_offset_keeps_its_zero_in_the_program() {
    let (mut c, tx) = uncalibrated(STOPS);
    sim(&mut c).servo(4).ignores_offset = true;
    tx.send(Command::SelfCalibrate).unwrap();
    finish_autocal(&mut c);
    let cal = c.config.find(4).unwrap().clone();
    assert!(cal.calibrated);
    assert!(said(&c, "Its zero is kept in this program"));
    let margin = degrees_as_counts(LIMIT_MARGIN_DEG);
    assert!(
        (cal.min_counts - (1000 + margin)).abs() <= 8,
        "limits in the frame the servo really has: {}",
        cal.min_counts
    );
    assert!((cal.max_counts - (3160 - margin)).abs() <= 8);
    assert!(
        (cal.zero_counts - 2080).abs() <= 8,
        "0° is still the middle of its travel: {}",
        cal.zero_counts
    );
    assert!(cal.degrees_of(cal.min_counts) < -90.0 && cal.degrees_of(cal.max_counts) > 90.0);
}

#[test]
fn an_arm_on_its_stock_five_volt_supply_is_not_turned_away() {
    assert_eq!(cal_torque(7.4), 600);
    assert_eq!(cal_torque(5.1), 871);
    assert_eq!(cal_torque(12.0), 400);
    let (mut c, tx) = uncalibrated(STOPS);
    run(&mut c, 0.2);
    assert!(
        !c.warned_low_voltage,
        "5.1 V is the stock supply, not a fault"
    );
    tx.send(Command::Doctor(Some(1))).unwrap();
    run(&mut c, 3.0);
    assert_eq!(c.health.clone().unwrap().lines[0].verdict, Verdict::Good);
    for id in 1..=6 {
        sim(&mut c).servo(id).volts = 4.0;
    }
    run(&mut c, 0.2);
    assert!(
        c.warned_low_voltage,
        "a supply that really is sagging is still named"
    );
}

// -- the hardware report -------------------------------------------------------------------

#[test]
fn the_hardware_report_says_how_the_servos_really_behave_and_puts_everything_back() {
    let (mut c, tx) = uncalibrated(STOPS);
    tx.send(Command::SelfCalibrate).unwrap();
    finish_autocal(&mut c);
    sim(&mut c).servo(3).ignores_offset = true;
    let before: Vec<(i32, bool)> = (1..=6u8)
        .map(|id| (sim(&mut c).servo(id).offset(), c.holding(id)))
        .collect();
    let registers: Vec<u16> = (1..=6u8)
        .map(|id| sim(&mut c).read_u16(id, REG_HOMING_OFFSET).unwrap())
        .collect();
    let shafts: Vec<f32> = (1..=6u8).map(|id| sim(&mut c).servo(id).shaft).collect();
    tx.send(Command::HardwareReport { moving: true }).unwrap();
    run(&mut c, 0.1);
    let report = c.hardware_report.clone().unwrap();
    let text = report.text;
    assert!(text.contains("SIMULATED"), "it says what it was run on");
    assert!(text.contains("== shoulder_pan (ID 1) =="));
    assert_eq!(
        text.matches("AS EXPECTED").count() - text.matches("NOT AS EXPECTED").count() * 2,
        5 - 1,
        "five servos shift their reading with the offset, one does not:\n{text}"
    );
    assert!(
        text.contains("NOT WRAPPED"),
        "and this firmware does not wrap a reading round the turn"
    );
    assert_eq!(text.matches("step ").count(), 6);
    assert!(text.contains("first movement after"));
    for (i, id) in (1..=6u8).enumerate() {
        assert_eq!(
            sim(&mut c).read_u16(id, REG_HOMING_OFFSET).unwrap(),
            registers[i],
            "offset put back"
        );
        assert_eq!(
            c.holding(id),
            before[i].1,
            "and it holds, or not, as before"
        );
    }
    run(&mut c, 0.5);
    for (i, id) in (1..=6u8).enumerate() {
        let moved = (sim(&mut c).servo(id).shaft - shafts[i]).abs();
        // (A joint with weight on it settles onto its rest while it is unpowered for the frame test.)
        assert!(moved <= 25.0, "joint {id} is back where it was: {moved}");
    }
}

// -- what 0° means ---------------------------------------------------------------------------

fn degrees(c: &Controller, id: u8) -> f32 {
    c.config.find(id).unwrap().degrees_of(pos(c, id))
}

#[test]
fn rest_is_zero_until_the_arm_is_calibrated_and_then_zero_is_the_dead_centre() {
    // An arm nobody has calibrated, as it is found on connecting.
    let (tx, rx) = std::sync::mpsc::channel();
    let mut config = ArmConfig::default();
    for id in 1..=6 {
        config.add_servo(id);
    }
    let mut c = Controller::new(
        Arc::new(Mutex::new(Shared::default())),
        rx,
        tx.clone(),
        config,
        true,
    );
    c.handle(Command::Connect { port: None }).unwrap();
    for (i, id) in (1..=6u8).enumerate() {
        let s = sim(&mut c).servo(id);
        s.stops = STOPS[i];
        s.volts = 5.1;
    }
    run(&mut c, 0.1);
    assert!(said(&c, "is taken as its rest, and reads 0°"));
    let rest: Vec<i32> = (1..=6u8).map(|id| pos(&c, id)).collect();
    for id in 1..=6u8 {
        assert!(
            degrees(&c, id).abs() < 0.2,
            "at first, where joint {id} rests reads 0°: {}",
            degrees(&c, id)
        );
        assert_eq!(
            c.config.find(id).unwrap().rest_counts,
            Some(rest[id as usize - 1])
        );
    }
    // Moved away, it reads how far it is from rest; Rest and Home both bring it back to 0°.
    tx.send(Command::Jog {
        id: 1,
        direction: 1,
    })
    .unwrap();
    run(&mut c, 0.5);
    tx.send(Command::Jog {
        id: 1,
        direction: 0,
    })
    .unwrap();
    run(&mut c, 0.5);
    assert!(degrees(&c, 1) > 30.0, "{}", degrees(&c, 1));
    tx.send(Command::GoRest).unwrap();
    run(&mut c, 3.0);
    assert!(degrees(&c, 1).abs() < 0.5, "Rest is 0°: {}", degrees(&c, 1));
    tx.send(Command::Jog {
        id: 1,
        direction: -1,
    })
    .unwrap();
    run(&mut c, 0.4);
    tx.send(Command::Jog {
        id: 1,
        direction: 0,
    })
    .unwrap();
    tx.send(Command::Home(true)).unwrap();
    run(&mut c, 3.0);
    tx.send(Command::Home(false)).unwrap();
    assert!(
        degrees(&c, 1).abs() < 0.5,
        "and so is Home: {}",
        degrees(&c, 1)
    );
    // Connected again with the arm somewhere else, the same pose is still 0°: it is not taken afresh
    // from wherever the arm happens to be.
    tx.send(Command::Jog {
        id: 3,
        direction: -1,
    })
    .unwrap();
    run(&mut c, 0.4);
    tx.send(Command::Jog {
        id: 3,
        direction: 0,
    })
    .unwrap();
    run(&mut c, 0.5);
    let away = degrees(&c, 3);
    for v in &mut c.views {
        v.online = false;
    }
    run(&mut c, 1.0);
    assert!(c.view(3).is_some(), "it is answering again");
    assert!(
        (degrees(&c, 3) - away).abs() < 0.5 && away < -30.0,
        "{away}"
    );
    // Calibrating starts from rest even on an arm that has never been calibrated: joint 3 is still
    // away from its rest pose when the button is pressed, and is brought back first.
    tx.send(Command::SelfCalibrate).unwrap();
    finish_autocal(&mut c);
    assert!(
        !said(&c, "does not apply"),
        "its rest pose is known to be good"
    );
    assert!(said(&c, "the arm goes to rest"));

    // Calibrated: 0° is the dead centre of each joint's travel, and rest is wherever that puts it.
    for (i, id) in (1..=6u8).enumerate() {
        let cal = c.config.find(id).unwrap().clone();
        assert!(cal.calibrated, "{}", cal.name);
        if STOPS[i].is_some() {
            let middle = (cal.min_counts + cal.max_counts) / 2;
            assert!(
                cal.degrees_of(middle).abs() < 0.2,
                "{}: 0° is the middle of its travel",
                cal.name
            );
            let (lo, hi) = cal.travel_degrees();
            assert!(
                (lo + hi).abs() < 0.5,
                "{}: as far one way as the other, {lo} and {hi}",
                cal.name
            );
        }
    }
    // The shoulder lift rests on its low end: its rest pose now reads about -91°, not 0°.
    let lift_rest = degrees(&c, 2);
    assert!(lift_rest < -80.0, "{lift_rest}");
    tx.send(Command::Home(true)).unwrap();
    run(&mut c, 5.0);
    tx.send(Command::Home(false)).unwrap();
    for id in [1u8, 2, 3, 4, 6] {
        assert!(
            degrees(&c, id).abs() < 0.6,
            "Home takes joint {id} to the dead centre: {}",
            degrees(&c, id)
        );
    }
    tx.send(Command::GoRest).unwrap();
    run(&mut c, 5.0);
    assert!(
        (degrees(&c, 2) - lift_rest).abs() < 1.0,
        "and Rest takes it back to where it rests"
    );
    for (i, id) in (1..=6u8).enumerate() {
        let shaft = sim(&mut c).servo(id).shaft;
        assert!(
            (shaft - rest[i] as f32).abs() <= 30.0,
            "joint {id} is back where the arm rested at the start"
        );
    }
}

#[test]
fn use_this_pose_moves_the_zero_of_a_joint_that_is_not_calibrated_and_only_of_such_a_joint() {
    let (mut c, tx) = uncalibrated(STOPS);
    c.config.find_mut(4).unwrap().calibrated = true;
    for id in [1u8, 4] {
        tx.send(Command::Jog { id, direction: 1 }).unwrap();
    }
    run(&mut c, 0.5);
    for id in [1u8, 4] {
        tx.send(Command::Jog { id, direction: 0 }).unwrap();
    }
    run(&mut c, 0.5);
    let four = degrees(&c, 4);
    assert!(degrees(&c, 1) > 30.0 && four > 30.0);
    tx.send(Command::SaveRestPose).unwrap();
    run(&mut c, 0.1);
    assert!(
        degrees(&c, 1).abs() < 0.2,
        "not calibrated: its new rest pose is its new 0°"
    );
    assert!(
        (degrees(&c, 4) - four).abs() < 0.2,
        "calibrated: its 0° stays in the middle of its travel"
    );
}

#[test]
fn calibrating_by_hand_keeps_the_rest_pose_and_centres_the_zero() {
    let (mut c, tx) = uncalibrated(STOPS);
    let rest = sim(&mut c).servo(1).shaft;
    tx.send(Command::ZeroAll).unwrap();
    run(&mut c, 0.2);
    assert!(
        degrees(&c, 1).abs() < 0.2,
        "let go, where it rests still reads 0°"
    );
    for k in 0..=260 {
        sim(&mut c).move_by_hand(1, 700.0 + k as f32 * 10.0);
        run(&mut c, 0.01);
    }
    tx.send(Command::SaveAllLimits).unwrap();
    run(&mut c, 0.3);
    let cal = c.config.find(1).unwrap().clone();
    assert!(cal.calibrated);
    assert!(
        cal.degrees_of((cal.min_counts + cal.max_counts) / 2).abs() < 0.2,
        "0° is the dead centre"
    );
    let offset = sim(&mut c).servo(1).offset();
    assert!(
        (cal.rest_counts.unwrap() + offset - rest as i32).abs() <= 2,
        "and Rest still means where it rested"
    );
}

// -- on screen, and past the end of the encoder ------------------------------------------------

#[test]
fn every_joint_starts_dead_centre_on_its_bar_and_the_bar_grows_from_there() {
    // By hand.
    let (mut c, tx) = uncalibrated(STOPS);
    tx.send(Command::ZeroAll).unwrap();
    run(&mut c, 0.2);
    for id in 1..=6u8 {
        let (lo, hi, at) = c.view(id).unwrap().bar.unwrap();
        assert!(
            lo.abs() < 0.2 && hi.abs() < 0.2 && at.abs() < 0.2,
            "joint {id} starts in the middle: {lo} {hi} {at}"
        );
    }
    let from = sim(&mut c).servo(1).shaft;
    for k in 0..=50 {
        sim(&mut c).move_by_hand(1, from + k as f32 * 10.0);
        run(&mut c, 0.01);
    }
    for k in 0..=80 {
        sim(&mut c).move_by_hand(1, from + 500.0 - k as f32 * 10.0);
        run(&mut c, 0.01);
    }
    let (lo, hi, at) = c.view(1).unwrap().bar.unwrap();
    assert!(
        (hi - 43.9).abs() < 1.0 && (lo + 26.4).abs() < 1.0 && (at + 26.4).abs() < 1.0,
        "{lo} {hi} {at}"
    );
    tx.send(Command::CancelArmCalibration).unwrap();
    run(&mut c, 0.1);

    // By itself: each joint starts in the middle, goes one way, comes back, goes the other way.
    let (mut c, tx) = uncalibrated(STOPS);
    tx.send(Command::SelfCalibrate).unwrap();
    run(&mut c, 0.1);
    for id in 1..=6u8 {
        let (lo, hi, at) = c.view(id).unwrap().bar.unwrap();
        assert!(
            lo.abs() < 1.0 && hi.abs() < 1.0 && at.abs() < 1.0,
            "joint {id} starts in the middle: {lo} {hi} {at}"
        );
    }
    for _ in 0..20 {
        if c.health.as_ref().unwrap().active == Some(1) {
            break;
        }
        run(&mut c, 0.1);
        c.touch_keys();
    }
    assert_eq!(c.health.as_ref().unwrap().active, Some(1));
    let mut seen_below = false;
    let mut seen_above = false;
    let mut t = 0.0;
    while c.health.as_ref().unwrap().active == Some(1) && t < 60.0 {
        run(&mut c, 0.1);
        c.touch_keys();
        t += 0.1;
        let (_, _, at) = c.view(1).unwrap().bar.unwrap();
        seen_below |= at < -50.0;
        assert!(seen_below || at < 5.0, "one way first: {at}");
        seen_above |= at > 50.0;
    }
    assert!(seen_below && seen_above, "then the other");
    run(&mut c, 1.0);
    let (lo, hi, at) = c.view(1).unwrap().bar.unwrap();
    assert!(
        (lo + 105.3).abs() < 2.0 && (hi - 123.2).abs() < 2.0,
        "the bar shows what was found either side of rest: {lo} {hi}"
    );
    assert!(
        at.abs() < 2.0,
        "and the dot is back in the middle, at rest: {at}"
    );
}

/// A base whose horn was put on off-centre: the arm rests with its encoder at 330, and its travel
/// (110° either way) runs past the end of the encoder's scale.
fn off_centre_base(wraps: bool) -> (Controller, Sender<Command>) {
    let mut stops = STOPS;
    stops[0] = Some((330.0 - 1250.0, 330.0 + 1250.0));
    let (mut c, tx) = uncalibrated(stops);
    sim(&mut c).servo(1).wraps = wraps;
    sim(&mut c).move_by_hand(1, 330.0);
    run(&mut c, 0.1);
    (c, tx)
}

fn sweep_base_by_hand(c: &mut Controller, tx: &Sender<Command>) {
    tx.send(Command::ZeroAll).unwrap();
    run(c, 0.2);
    let path: Vec<f32> = (0..=125)
        .map(|k| 330.0 - k as f32 * 10.0)
        .chain((0..=250).map(|k| -920.0 + k as f32 * 10.0))
        .collect();
    for p in path {
        sim(c).move_by_hand(1, p);
        run(c, 0.01);
    }
    tx.send(Command::SaveAllLimits).unwrap();
    run(c, 0.5);
}

#[test]
fn a_travel_that_runs_past_the_end_of_the_encoder_is_calibrated_when_the_servo_carries_readings_round(
) {
    let (mut c, tx) = off_centre_base(true);
    sweep_base_by_hand(&mut c, &tx);
    assert!(
        said(&c, "carries it round the turn"),
        "the servo was asked, not assumed"
    );
    let cal = c.config.find(1).unwrap().clone();
    assert!(cal.calibrated);
    let margin = degrees_as_counts(LIMIT_MARGIN_DEG);
    assert!(
        (cal.max_counts - cal.min_counts - (2500 - 2 * margin)).abs() <= 4,
        "{}..{}",
        cal.min_counts,
        cal.max_counts
    );
    assert!(
        ((cal.min_counts + cal.max_counts) / 2 - CENTRE).abs() <= 1,
        "0° is the dead centre"
    );
    // And it can be driven right through the place where the encoder starts again.
    tx.send(Command::HoldAll).unwrap();
    tx.send(Command::SetSpeed(2)).unwrap();
    run(&mut c, 0.2);
    for (direction, stop) in [(-1i8, 330.0 - 1250.0), (1, 330.0 + 1250.0)] {
        tx.send(Command::Jog { id: 1, direction }).unwrap();
        let mut readings = Vec::new();
        for _ in 0..120 {
            run(&mut c, 0.1);
            readings.push(pos(&c, 1));
        }
        tx.send(Command::Jog {
            id: 1,
            direction: 0,
        })
        .unwrap();
        run(&mut c, 0.3);
        let shaft = sim(&mut c).servo(1).shaft;
        assert!(
            (shaft - stop).abs() > 10.0 && (shaft - stop).abs() < 40.0,
            "it stops just short of its end: {shaft} for {stop}"
        );
        assert!(
            readings.windows(2).all(|w| (w[1] - w[0]).abs() < 400),
            "and its reading never jumps on the way"
        );
    }
}

#[test]
fn the_same_travel_is_refused_plainly_when_the_servo_does_not() {
    let (mut c, tx) = off_centre_base(false);
    sweep_base_by_hand(&mut c, &tx);
    assert!(said(&c, "does not carry it round the turn"));
    assert!(said(&c, "half a turn off"));
    assert!(
        !c.config.find(1).unwrap().calibrated,
        "nothing wrong was stored"
    );
    assert_eq!(
        sim(&mut c).servo(1).offset(),
        0,
        "and its settings are as they were"
    );
    // By itself, the arm cannot take that joint past the end of its encoder either, and says so.
    let (mut c, tx) = off_centre_base(false);
    tx.send(Command::SelfCalibrate).unwrap();
    finish_autocal(&mut c);
    let report = c.health.clone().unwrap();
    let line = report.lines.iter().find(|l| l.id == 1).unwrap();
    assert_eq!(line.verdict, Verdict::NeedsYou);
    assert!(
        line.text.contains("goes on past there") && line.text.contains("by hand"),
        "{}",
        line.text
    );
    assert!(!c.config.find(1).unwrap().calibrated);
}

// -- the dance ---------------------------------------------------------------------------------

/// An arm calibrated with real ends, at rest, on a 5 V supply. Returns where each shaft rests.
fn ready_to_dance() -> (Controller, Sender<Command>, Vec<f32>) {
    let (mut c, tx) = uncalibrated(STOPS);
    tx.send(Command::SelfCalibrate).unwrap();
    finish_autocal(&mut c);
    let rest = (1..=6u8).map(|id| sim(&mut c).servo(id).shaft).collect();
    (c, tx, rest)
}

/// Let the arm dance for a while, with the window confirming it is there.
fn dance_for(c: &mut Controller, seconds: f32) {
    for _ in 0..(seconds / 0.05).round() as usize {
        run(c, 0.05);
        c.touch_keys();
    }
}

fn at_rest(c: &mut Controller, rest: &[f32]) -> bool {
    (1..=6u8).all(|id| (sim(c).servo(id).shaft - rest[id as usize - 1]).abs() <= 30.0)
}

#[test]
fn each_of_the_five_dances_goes_round_and_round_smoothly_until_it_is_switched_off() {
    for (index, genre) in crate::dance::GENRES.iter().enumerate().take(5) {
        let (mut c, tx, rest) = ready_to_dance();
        tx.send(Command::SetGenre(index)).unwrap();
        tx.send(Command::Dance(true)).unwrap();
        dance_for(&mut c, 0.1);
        assert!(matches!(c.program, Program::Dance(_)), "{}", genre.name);
        assert_eq!(c.config.dance_genre, index);
        // Well over two laps, a tick at a time.
        let lap = crate::dance::lap_beats(genre) * genre.beat * crate::dance::SLOW_ON_FIVE_VOLTS;
        let mut low = [f32::MAX; 6];
        let mut high = [f32::MIN; 6];
        let mut ticks = 0;
        let mut behind = 0;
        let mut held_back = 0;
        let mut hardest = 0.0f32;
        let mut fastest = 0.0f32;
        let mut last: Vec<f32> = (1..=6u8).map(|id| c.joints[&id].axis.vel).collect();
        // The moves in the order they were played.
        let mut played: Vec<&str> = Vec::new();
        for tick in 0..((lap * 2.6 + 4.0) / TICK_S) as usize {
            run(&mut c, TICK_S);
            c.touch_keys();
            ticks += 1;
            if let Program::Dance(d) = &c.program {
                if played.last() != Some(&d.figure) {
                    played.push(d.figure);
                }
            }
            for (i, id) in (1..=6u8).enumerate() {
                let cal = c.config.find(id).unwrap().clone();
                let reading = pos(&c, id);
                assert!(
                    reading >= cal.min_counts - 2 && reading <= cal.max_counts + 2,
                    "{}: {} stays inside its travel: {reading}",
                    genre.name,
                    cal.name
                );
                let servo = sim(&mut c).servo(id);
                low[i] = low[i].min(servo.shaft);
                high[i] = high[i].max(servo.shaft);
                // Once it has walked to the middle and the music is up.
                if tick > 600 {
                    fastest = fastest.max(servo.speed.abs());
                }
                let joint = &c.joints[&id];
                hardest = hardest.max((joint.axis.vel - last[i]).abs() / TICK_S);
                last[i] = joint.axis.vel;
                if (joint.axis.pos - reading as f32).abs() > counts(5.0) {
                    behind += 1;
                }
                if joint.held_back {
                    held_back += 1;
                }
            }
        }
        assert!(
            matches!(c.program, Program::Dance(_)),
            "{}: it is still dancing",
            genre.name
        );
        // Round and round: after warming up, the same moves in the same order, lap after lap.
        assert_eq!(played[0], "warming up");
        let moves: Vec<&str> = genre.moves.iter().map(|m| m.name).collect();
        let n = moves.len();
        assert!(
            played.len() > 2 * n,
            "{}: more than two laps were played: {played:?}",
            genre.name
        );
        for (k, name) in played[1..].iter().enumerate() {
            assert_eq!(
                *name,
                moves[k % n],
                "{}: move {k} of {played:?}",
                genre.name
            );
        }
        let swings: Vec<f32> = (0..6).map(|i| deg(high[i] - low[i])).collect();
        println!(
            "{:8} swings {swings:.0?} fastest {:.0} °/s, behind {:.2}%, held back {:.2}%",
            genre.name,
            deg(fastest),
            100.0 * behind as f32 / (ticks * 6) as f32,
            100.0 * held_back as f32 / (ticks * 6) as f32
        );
        for (i, id) in (1..=6u8).enumerate() {
            let swing = swings[i];
            assert!(
                swing >= 25.0,
                "{}: {} has a real part in it: {swing:.0}° from end to end",
                genre.name,
                c.name(id)
            );
        }
        assert!(
            deg(fastest) >= 110.0,
            "{}: it has a punch: the fastest any joint goes is {:.0} °/s",
            genre.name,
            deg(fastest)
        );
        assert!(
            deg(fastest) <= 185.0,
            "{}: nothing is flung about: the fastest any joint goes is {:.0} °/s",
            genre.name,
            deg(fastest)
        );
        assert!(
            deg(hardest) <= 5100.0,
            "{}: no setpoint ever jerks: {:.0} °/s²",
            genre.name,
            deg(hardest)
        );
        let share = |n: i32| n as f32 / (ticks * 6) as f32;
        assert!(
            share(behind) < 0.01,
            "{}: the joints keep up, on 5 V: {:.1}% of the time more than 5° behind",
            genre.name,
            share(behind) * 100.0
        );
        assert!(
            share(held_back) < 0.005,
            "{}: and are never left behind: {:.2}%",
            genre.name,
            share(held_back) * 100.0
        );

        // Switched off, it goes straight to rest from wherever it was, and stays there.
        tx.send(Command::Dance(false)).unwrap();
        run(&mut c, 0.05);
        assert!(matches!(c.program, Program::None) && c.is_resting());
        let mut t = 0.0;
        while c.is_resting() {
            assert!(t < 8.0, "{}: it gets there", genre.name);
            run(&mut c, 0.05);
            t += 0.05;
        }
        run(&mut c, 0.5);
        assert!(at_rest(&mut c, &rest), "{}: back at rest", genre.name);
        assert!(said(&c, "Dance switched off. Going back to rest."));
        let here: Vec<i32> = (1..=6u8).map(|id| pos(&c, id)).collect();
        run(&mut c, 1.0);
        assert_eq!(
            here,
            (1..=6u8).map(|id| pos(&c, id)).collect::<Vec<_>>(),
            "and holding still"
        );
    }
}

#[test]
fn the_dance_can_be_changed_while_it_is_dancing() {
    let (mut c, tx, rest) = ready_to_dance();
    // Chosen before dancing, it is only remembered.
    tx.send(Command::SetGenre(1)).unwrap();
    run(&mut c, 0.1);
    assert!(matches!(c.program, Program::None) && c.config.dance_genre == 1);
    assert!(said(&c, "Dance: Disco."));
    tx.send(Command::Dance(true)).unwrap();
    dance_for(&mut c, 11.3);
    let figure = |c: &Controller| match &c.program {
        Program::Dance(d) => (d.genre, d.figure),
        _ => (99, ""),
    };
    assert_eq!(figure(&c).0, 1);
    // Changed in mid-step: the new dance takes over on a ramp, with no stop and no jump.
    let before: Vec<f32> = (1..=6u8).map(|id| c.joints[&id].axis.vel).collect();
    let was: Vec<f32> = (1..=6u8).map(|id| c.joints[&id].axis.pos).collect();
    tx.send(Command::SetGenre(2)).unwrap();
    run(&mut c, TICK_S);
    assert_eq!(figure(&c), (2, "warming up"));
    for (i, id) in (1..=6u8).enumerate() {
        let joint = &c.joints[&id];
        assert!(
            deg((joint.axis.vel - before[i]).abs() / TICK_S) <= 5100.0,
            "joint {id} changes dance on a ramp"
        );
        assert!(
            deg((joint.axis.pos - was[i]).abs()) <= 2.0,
            "and from where it was"
        );
    }
    dance_for(&mut c, 12.0);
    assert_eq!(figure(&c).0, 2);
    assert!(
        crate::dance::GENRES[2]
            .moves
            .iter()
            .any(|m| m.name == figure(&c).1),
        "the waltz is playing: {:?}",
        figure(&c)
    );
    assert!(said(&c, "Dance: Waltz."));
    // An index that does not exist is the last dance, not a crash.
    tx.send(Command::SetGenre(99)).unwrap();
    dance_for(&mut c, 3.0);
    assert_eq!(figure(&c).0, crate::dance::GENRES.len() - 1);
    tx.send(Command::Dance(false)).unwrap();
    run(&mut c, 8.0);
    assert!(at_rest(&mut c, &rest));
}

/// Turn the base with its key for a while, let go, and say where it stands (in counts).
fn turn_base(c: &mut Controller, tx: &Sender<Command>, direction: i8, seconds: f32) -> f32 {
    tx.send(Command::Jog { id: 1, direction }).unwrap();
    run(c, seconds);
    tx.send(Command::Jog {
        id: 1,
        direction: 0,
    })
    .unwrap();
    run(c, 0.6);
    pos(c, 1) as f32
}

/// The middle of the base's swing over the next `seconds` of dancing, and its two ends, in counts.
fn base_swing(c: &mut Controller, seconds: f32) -> (f32, f32, f32) {
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for _ in 0..(seconds / 0.05).round() as usize {
        run(c, 0.05);
        c.touch_keys();
        let at = pos(c, 1) as f32;
        lo = lo.min(at);
        hi = hi.max(at);
    }
    ((lo + hi) / 2.0, lo, hi)
}

#[test]
fn it_dances_facing_whichever_way_it_stands_when_dance_is_clicked() {
    for (direction, genre) in [(1i8, 0usize), (-1, 1), (1, 3), (-1, 4)] {
        let (mut c, tx, rest) = ready_to_dance();
        let cal = c.config.find(1).unwrap().clone();
        let middle = (cal.min_counts + cal.max_counts) as f32 / 2.0;
        // Turned well off to one side, but not to the end.
        let facing = turn_base(&mut c, &tx, direction, 0.55);
        assert!(
            deg((facing - middle).abs()) > 40.0,
            "turned {:.0}° off the middle",
            deg(facing - middle)
        );
        tx.send(Command::SetGenre(genre)).unwrap();
        tx.send(Command::Dance(true)).unwrap();
        dance_for(&mut c, 4.0);
        assert!(
            said(&c, "facing the way it stands:"),
            "nothing had to be turned in"
        );
        // (Before the one move of the dance that takes the base from end to end of its travel.)
        let (centre, lo, hi) = base_swing(&mut c, 24.0);
        assert!(
            deg((centre - facing).abs()) <= 6.0,
            "dance {genre}: the base dances around where it stood: {:.0}° off",
            deg(centre - facing)
        );
        assert!(
            deg(hi - lo) >= 40.0,
            "and it really swings there: {:.0}°",
            deg(hi - lo)
        );
        assert!(lo >= cal.min_counts as f32 && hi <= cal.max_counts as f32);
        // Another dance chosen meanwhile faces the same way; it does not drift to where the swing was.
        tx.send(Command::SetGenre(2)).unwrap();
        dance_for(&mut c, 4.0);
        let (centre, _, _) = base_swing(&mut c, 26.0);
        assert!(
            deg((centre - facing).abs()) <= 6.0,
            "the next dance faces the same way: {:.0}° off",
            deg(centre - facing)
        );
        tx.send(Command::Dance(false)).unwrap();
        run(&mut c, 8.0);
        assert!(
            at_rest(&mut c, &rest),
            "and switched off, it is back at rest"
        );
    }

    // Right at the end of its travel there is no room to dance: it is turned in only as far as it
    // needs, says so, and stays on that side and inside its travel.
    for direction in [1i8, -1] {
        let (mut c, tx, _rest) = ready_to_dance();
        let cal = c.config.find(1).unwrap().clone();
        let middle = (cal.min_counts + cal.max_counts) as f32 / 2.0;
        let facing = turn_base(&mut c, &tx, direction, 3.0);
        let end = if facing > middle {
            cal.max_counts
        } else {
            cal.min_counts
        } as f32;
        assert!(
            deg((facing - end).abs()) <= 2.0,
            "it is at the end of its travel"
        );
        tx.send(Command::SetGenre(1)).unwrap();
        tx.send(Command::Dance(true)).unwrap();
        dance_for(&mut c, 4.0);
        assert!(said(&c, "from the end of its travel, for room to move"));
        let (centre, lo, hi) = base_swing(&mut c, 22.0);
        assert!(
            lo >= cal.min_counts as f32 + counts(2.0) && hi <= cal.max_counts as f32 - counts(2.0),
            "it stays clear of both ends"
        );
        assert!(
            (centre - middle).signum() == (facing - middle).signum()
                && deg((centre - facing).abs()) <= 40.0,
            "and on the side it was facing: {:.0}° from where it stood",
            deg(centre - facing)
        );
        assert!(
            deg(hi - lo) >= 30.0,
            "with room to move: {:.0}°",
            deg(hi - lo)
        );
    }
}

#[test]
fn switched_off_at_any_moment_it_ends_at_rest() {
    for seconds in [0.4, 1.3, 3.7, 9.1, 17.6, 23.3, 31.9] {
        let (mut c, tx, rest) = ready_to_dance();
        tx.send(Command::Dance(true)).unwrap();
        dance_for(&mut c, seconds);
        // The setpoints do not stop and start again: they turn for rest at the speed they had.
        let before: Vec<f32> = (1..=6u8).map(|id| c.joints[&id].axis.vel).collect();
        tx.send(Command::Dance(false)).unwrap();
        run(&mut c, TICK_S);
        for (i, id) in (1..=6u8).enumerate() {
            let change = (c.joints[&id].axis.vel - before[i]).abs() / TICK_S;
            assert!(deg(change) <= 5100.0, "switched off after {seconds} s, joint {id} is turned for rest on a ramp: {:.0} °/s²", deg(change));
        }
        run(&mut c, 8.0);
        assert!(
            at_rest(&mut c, &rest),
            "switched off after {seconds} s, it is at rest"
        );
        assert!(!c.is_resting() && matches!(c.program, Program::None));
    }
}

fn dancing(c: &Controller) -> bool {
    matches!(c.program, Program::Dance(_))
}

/// How far a joint swings over the next `seconds` of dancing, in degrees, and the fastest it goes.
fn swing_of(c: &mut Controller, id: u8, seconds: f32) -> (f32, f32) {
    let (mut lo, mut hi, mut fastest) = (f32::MAX, f32::MIN, 0.0f32);
    for _ in 0..(seconds / TICK_S).round() as usize {
        run(c, TICK_S);
        let servo = sim(c).servo(id);
        lo = lo.min(servo.shaft);
        hi = hi.max(servo.shaft);
        fastest = fastest.max(servo.speed.abs());
    }
    (deg(hi - lo), deg(fastest))
}

#[test]
fn the_dance_is_a_latch_and_nothing_but_switching_it_off_ends_it() {
    let (mut c, tx, rest) = ready_to_dance();
    tx.send(Command::Dance(true)).unwrap();
    dance_for(&mut c, 5.0);

    // Keys do not drive a dancing arm, and do not stop it: not a move key, not Home, not L.
    tx.send(Command::Jog {
        id: 1,
        direction: 1,
    })
    .unwrap();
    tx.send(Command::Home(true)).unwrap();
    tx.send(Command::SetMode(Mode::Teleop)).unwrap();
    run(&mut c, 0.3);
    assert!(dancing(&c) && !c.is_resting() && c.mode == Mode::Keyboard);
    assert!(
        matches!(c.joints[&1].axis.drive, Drive::Follow { .. }),
        "the base is still the dance's"
    );
    assert!(said(
        &c,
        "The arm is dancing, so the keys are not driving it."
    ));
    tx.send(Command::Jog {
        id: 1,
        direction: 0,
    })
    .unwrap();

    // The window out of sight, or busy: half a minute with nobody confirming anything.
    for _ in 0..600 {
        run(&mut c, 0.05);
        c.run_watchdog();
    }
    assert!(dancing(&c), "it goes on with the window gone");

    // Something in the way of a joint: said, and the dance goes on, that joint doing what it can.
    let wrist = sim(&mut c).servo(4).shaft;
    sim(&mut c).servo(4).stops = Some((wrist - 4.0, wrist + 4.0));
    run(&mut c, 15.0);
    assert!(dancing(&c), "a joint in something's way does not end it");
    assert!(said(&c, "short of where the dance was taking it"));
    assert!(swing_of(&mut c, 1, 8.0).0 > 15.0, "the others dance on");
    assert!(
        swing_of(&mut c, 4, 12.0).0 < 3.0 && c.holding(4),
        "the wrist stays where it was stopped, held"
    );
    // Free again, and the dance chosen again: it has the whole of its travel to try once more.
    sim(&mut c).servo(4).stops = STOPS[3];
    tx.send(Command::SetGenre(0)).unwrap();
    run(&mut c, 4.0);
    assert!(
        swing_of(&mut c, 4, 12.0).0 > 15.0,
        "and so does the wrist once it is free"
    );
    assert!(dancing(&c));

    // Switched off, and only then: back to rest.
    tx.send(Command::Dance(false)).unwrap();
    run(&mut c, 8.0);
    assert!(!dancing(&c) && at_rest(&mut c, &rest));

    // Rest ends it too, being asked for; and Space stops it dead where it is.
    tx.send(Command::Dance(true)).unwrap();
    run(&mut c, 6.0);
    tx.send(Command::GoRest).unwrap();
    run(&mut c, 8.0);
    assert!(!dancing(&c) && at_rest(&mut c, &rest));
    tx.send(Command::Dance(true)).unwrap();
    run(&mut c, 7.0);
    tx.send(Command::Estop(true)).unwrap();
    run(&mut c, 0.6);
    assert!(c.estop && !dancing(&c) && !c.is_resting());
    let here: Vec<i32> = (1..=6u8).map(|id| pos(&c, id)).collect();
    run(&mut c, 1.0);
    for (i, id) in (1..=6u8).enumerate() {
        assert!(
            (pos(&c, id) - here[i]).abs() <= 4,
            "joint {id} stays where it stopped"
        );
    }
    assert!(
        !at_rest(&mut c, &rest),
        "it stopped where it was, not at rest"
    );
}

/// How far each joint is taken towards the two ends of its calibrated travel over the next
/// `seconds` of dancing, as shares of the half travel: (towards the low end, towards the high end).
fn extents(c: &mut Controller, seconds: f32) -> Vec<(f32, f32)> {
    let mut low = [f32::MAX; 6];
    let mut high = [f32::MIN; 6];
    for _ in 0..(seconds / 0.02).round() as usize {
        run(c, 0.02);
        for (i, id) in (1..=6u8).enumerate() {
            let at = pos(c, id) as f32;
            low[i] = low[i].min(at);
            high[i] = high[i].max(at);
        }
    }
    (1..=6u8)
        .enumerate()
        .map(|(i, id)| {
            let cal = c.config.find(id).unwrap();
            let (lo, hi) = if cal.free_rotation {
                (0.0, POSITION_MAX as f32)
            } else {
                (cal.min_counts as f32, cal.max_counts as f32)
            };
            let (mid, half) = ((lo + hi) / 2.0, (hi - lo) / 2.0);
            ((mid - low[i]) / half, (high[i] - mid) / half)
        })
        .collect()
}

#[test]
fn every_dance_takes_every_joint_the_gripper_too_to_both_ends_of_its_travel() {
    for (index, genre) in crate::dance::GENRES.iter().enumerate() {
        let (mut c, tx, rest) = ready_to_dance();
        tx.send(Command::SetGenre(index)).unwrap();
        tx.send(Command::Dance(true)).unwrap();
        run(&mut c, 4.0);
        let lap = crate::dance::lap_beats(genre) * genre.beat * crate::dance::SLOW_ON_FIVE_VOLTS;
        let reached = extents(&mut c, lap + 2.0);
        println!("{:10} {reached:.2?}", genre.name);
        for (i, (low, high)) in reached.iter().enumerate() {
            let name = c.name(i as u8 + 1);
            assert!(
                *low >= 0.80 && *high >= 0.80,
                "{}: {name} is taken to both ends of its travel: {low:.2} and {high:.2} of the way",
                genre.name
            );
            assert!(
                *low <= 0.99 && *high <= 0.99,
                "{}: {name} is kept clear of the very end: {low:.2} and {high:.2}",
                genre.name
            );
        }
        assert!(dancing(&c));
        assert!(
            !said(&c, "short of where the dance was taking it"),
            "{}: nothing was in the way",
            genre.name
        );
        tx.send(Command::Dance(false)).unwrap();
        run(&mut c, 9.0);
        assert!(at_rest(&mut c, &rest), "{}: and back to rest", genre.name);
    }
}

#[test]
fn a_joint_that_meets_something_on_its_way_to_an_end_is_not_left_pushing_against_it() {
    let (mut c, tx, _rest) = ready_to_dance();
    tx.send(Command::SetGenre(5)).unwrap();
    tx.send(Command::Dance(true)).unwrap();
    run(&mut c, 3.0);
    // Something stands in the wrist's way, a good third short of one end of its travel.
    let cal = c.config.find(4).unwrap().clone();
    let offset = sim(&mut c).servo(4).shaft - pos(&c, 4) as f32;
    let wall = cal.max_counts as f32 - counts(60.0);
    sim(&mut c).servo(4).stops = Some((STOPS[3].unwrap().0, wall + offset));
    let lap = crate::dance::lap_beats(crate::dance::genre(5)) * 0.75 * 1.15;
    let mut pushing = 0;
    let mut ticks = 0;
    for _ in 0..((lap * 2.0) / TICK_S) as usize {
        run(&mut c, TICK_S);
        ticks += 1;
        if c.joints.get(&4).map(|j| j.held_back).unwrap_or(false) {
            pushing += 1;
        }
    }
    assert!(dancing(&c));
    assert!(said(&c, "wrist_flex stopped"));
    assert!(said(&c, "It is kept short of that while this dance is on"));
    let share = pushing as f32 / ticks as f32;
    assert!(
        share < 0.03,
        "it is not left pushing: held back {:.1}% of the time",
        share * 100.0
    );
    assert!(
        sim(&mut c).servo(4).fault == 0 && c.holding(4),
        "and nothing tripped"
    );
    assert!(!said(&c, "cut out"), "nor did it cut out");
    let reached = extents(&mut c, lap);
    assert!(
        reached[3].1 < 0.45 && reached[3].0 >= 0.80,
        "it keeps to the room it has: {:?}",
        reached[3]
    );
    // With the way clear, switching the dance off and on gives it the whole way again; the
    // others never stopped going to their ends.
    sim(&mut c).servo(4).stops = STOPS[3];
    tx.send(Command::Dance(false)).unwrap();
    run(&mut c, 6.0);
    tx.send(Command::Dance(true)).unwrap();
    run(&mut c, 4.0);
    let reached = extents(&mut c, lap);
    assert!(
        reached[3].1 >= 0.80,
        "the wrist reaches its end again: {:.2}",
        reached[3].1
    );
    assert!(
        reached[0].0 >= 0.80 && reached[0].1 >= 0.80,
        "the base goes to its ends"
    );
}

#[test]
fn a_motor_that_fails_during_the_dance_is_put_right_and_joins_in_again() {
    // It lets go by itself, or its protection trips: held again, and eased back into the dance.
    for tripped in [false, true] {
        let (mut c, tx, rest) = ready_to_dance();
        tx.send(Command::Dance(true)).unwrap();
        run(&mut c, 7.3);
        if tripped {
            sim(&mut c).servo(4).fault = 0x20;
        } else {
            sim(&mut c).write(4, REG_TORQUE_ENABLE, &[0]).unwrap();
        }
        let (_, fastest) = swing_of(&mut c, 4, 4.0);
        assert!(dancing(&c), "tripped {tripped}: the dance stays on");
        assert!(c.holding(4), "it is held again");
        assert!(said(&c, "A motor fault (wrist_flex). The dance stays on"));
        assert!(
            fastest <= 185.0,
            "and comes back in without being thrown: {fastest:.0} °/s"
        );
        let (swing, _) = swing_of(&mut c, 4, 12.0);
        assert!(swing > 15.0, "it is dancing again: {swing:.0}°");
        tx.send(Command::Dance(false)).unwrap();
        run(&mut c, 8.0);
        assert!(at_rest(&mut c, &rest));
    }

    // It stops answering: the others dance on without it, and it joins in when it answers again,
    // whether or not it lost its power meanwhile.
    for power_cycled in [false, true] {
        let (mut c, tx, rest) = ready_to_dance();
        tx.send(Command::SetGenre(4)).unwrap();
        tx.send(Command::Dance(true)).unwrap();
        run(&mut c, 6.4);
        sim(&mut c).servo(2).id = 99;
        run(&mut c, 0.5);
        assert!(dancing(&c), "the dance stays on");
        assert!(said(
            &c,
            "shoulder_lift has dropped out of the dance: it stopped answering. The dance goes on"
        ));
        assert!(swing_of(&mut c, 1, 8.0).0 > 15.0, "the others dance on");
        if power_cycled {
            sim(&mut c).write(99, REG_TORQUE_ENABLE, &[0]).unwrap();
            run(&mut c, 1.0);
        }
        sim(&mut c).servo(99).id = 2;
        let (_, fastest) = swing_of(&mut c, 2, 4.0);
        assert!(
            dancing(&c) && c.holding(2),
            "power cycled {power_cycled}: held and dancing"
        );
        assert!(said(&c, "shoulder_lift is back in the dance."));
        assert!(fastest <= 185.0, "it walks back in: {fastest:.0} °/s");
        assert!(swing_of(&mut c, 2, 12.0).0 > 10.0, "and dances");
        tx.send(Command::Dance(false)).unwrap();
        run(&mut c, 8.0);
        assert!(at_rest(&mut c, &rest), "switched off, all six are at rest");
    }

    // It cuts out again and again: given a minute, then tried again, the dance on all the while.
    let (mut c, tx, _rest) = ready_to_dance();
    tx.send(Command::Dance(true)).unwrap();
    run(&mut c, 6.0);
    for _ in 0..=RECOVERIES_PER_MINUTE {
        sim(&mut c).write(3, REG_TORQUE_ENABLE, &[0]).unwrap();
        run(&mut c, 1.2);
    }
    assert!(dancing(&c) && !c.holding(3));
    assert!(said(
        &c,
        "elbow_flex has dropped out of the dance: it cut out too often"
    ));
    run(&mut c, 62.0);
    assert!(
        dancing(&c) && c.holding(3),
        "after its minute it is held again"
    );
    assert!(said(&c, "elbow_flex is back in the dance."));
    assert!(swing_of(&mut c, 3, 12.0).0 > 15.0);

    // Let go by hand in mid-dance, it stays out until it is held by hand again.
    tx.send(Command::Torque { id: 6, on: false }).unwrap();
    run(&mut c, 70.0);
    assert!(
        dancing(&c) && !c.holding(6),
        "a joint let go on purpose is left alone"
    );
    tx.send(Command::Torque { id: 6, on: true }).unwrap();
    run(&mut c, 3.0);
    assert!(c.holding(6) && swing_of(&mut c, 6, 12.0).0 > 10.0);
}

#[test]
fn a_hot_servo_makes_the_dance_smaller_until_it_has_cooled_and_does_not_end_it() {
    let (mut c, tx, _rest) = ready_to_dance();
    tx.send(Command::SetGenre(1)).unwrap();
    tx.send(Command::Dance(true)).unwrap();
    run(&mut c, 8.0);
    let lap = crate::dance::lap_beats(crate::dance::genre(1)) * 0.545 * 1.15;
    let full = swing_of(&mut c, 3, lap).0;
    sim(&mut c).servo(3).regs[REG_PRESENT_TEMPERATURE as usize] = 62;
    run(&mut c, 6.0);
    assert!(dancing(&c), "the dance stays on");
    assert!(said(
        &c,
        "elbow_flex is at 62 °C: the dance goes on at half size"
    ));
    let half = swing_of(&mut c, 3, lap).0;
    assert!(
        half <= full * 0.62 && half >= full * 0.38,
        "half the size: {half:.0}° against {full:.0}°"
    );
    sim(&mut c).servo(3).regs[REG_PRESENT_TEMPERATURE as usize] = 50;
    run(&mut c, 6.0);
    assert!(said(&c, "Cooled down: the dance is back to full size."));
    let again = swing_of(&mut c, 3, lap).0;
    assert!(
        again >= full * 0.9,
        "full size again: {again:.0}° against {full:.0}°"
    );
    assert!(dancing(&c));
}

// -- whatever goes wrong with a motor, the arm ends at rest -----------------------------------

/// A calibrated arm, held, standing in the middle of every joint's travel: well away from rest.
fn away_from_rest() -> (Controller, Sender<Command>, Vec<f32>) {
    let (mut c, tx, rest) = ready_to_dance();
    tx.send(Command::Home(true)).unwrap();
    run(&mut c, 6.0);
    tx.send(Command::Home(false)).unwrap();
    run(&mut c, 0.5);
    assert!(!at_rest(&mut c, &rest), "it is standing away from rest");
    (c, tx, rest)
}

#[test]
fn a_motor_that_cuts_out_sends_the_whole_arm_back_to_rest() {
    // Standing still, away from rest: the elbow lets go by itself.
    let (mut c, _tx, rest) = away_from_rest();
    sim(&mut c).write(3, REG_TORQUE_ENABLE, &[0]).unwrap();
    run(&mut c, 0.8);
    assert!(c.holding(3), "it is held again by itself");
    assert!(c.is_resting(), "and the arm is on its way to rest");
    assert!(said(
        &c,
        "A motor fault (elbow_flex). Going back to rest: 6 joints together."
    ));
    // Unhurried: nothing goes faster than the fault speed allows (with a little to catch up).
    let mut fastest = 0.0f32;
    for _ in 0..800 {
        run(&mut c, TICK_S);
        for id in 1..=6u8 {
            fastest = fastest.max(sim(&mut c).servo(id).speed.abs());
        }
    }
    assert!(
        deg(fastest) <= 90.0,
        "it goes back gently: {:.0} °/s",
        deg(fastest)
    );
    assert!(at_rest(&mut c, &rest), "every joint is at rest");
    assert!(!c.is_resting());
}

#[test]
fn a_motor_that_stops_answering_follows_the_others_to_rest_when_it_answers_again() {
    for power_cycled in [false, true] {
        // On its way home (the middle of every joint's travel) when a cable comes out.
        let (mut c, tx, rest) = ready_to_dance();
        tx.send(Command::Home(true)).unwrap();
        run(&mut c, 1.0);
        sim(&mut c).servo(2).id = 99;
        run(&mut c, 0.2);
        assert!(said(&c, "shoulder_lift stopped answering (its cable, or the servo power). Going back to rest: 5 joints together. Space stops it. shoulder_lift cannot be driven now and follows when it can."));
        run(&mut c, 8.0);
        for id in [1u8, 3, 4, 5, 6] {
            assert!(
                (sim(&mut c).servo(id).shaft - rest[id as usize - 1]).abs() <= 30.0,
                "joint {id} went to rest without it"
            );
        }
        // Back in (after losing its power as well, or not): it goes to rest too.
        if power_cycled {
            sim(&mut c).write(99, REG_TORQUE_ENABLE, &[0]).unwrap();
        }
        sim(&mut c).servo(99).id = 2;
        run(&mut c, 10.0);
        assert!(
            at_rest(&mut c, &rest),
            "power cycled {power_cycled}: it followed"
        );
        assert!(c.holding(2) && !c.is_resting());
        assert!(said(
            &c,
            if power_cycled {
                "A motor fault (shoulder_lift). Going back to rest"
            } else {
                "shoulder_lift is answering again. Going back to rest"
            }
        ));
    }
}

#[test]
fn when_the_board_itself_goes_the_arm_goes_to_rest_as_soon_as_it_is_back() {
    let (mut c, _tx, rest) = away_from_rest();
    // The USB cable comes out: the servos keep their power and hold; nothing can be asked of them.
    let board = c.bus.take();
    c.lose_board();
    assert!(said(&c, "When it is back, the arm goes to rest."));
    assert!(c.rest_when_back && c.joints.is_empty());
    // And goes back in.
    c.bus = board;
    c.after_connect();
    run(&mut c, 1.0);
    assert!(said(
        &c,
        "The board is answering again. Going back to rest: 6 joints together."
    ));
    run(&mut c, 9.0);
    assert!(at_rest(&mut c, &rest), "the arm is at rest");
    assert!(!c.rest_when_back);

    // An arm nobody was holding is not woken up by it.
    let (mut c, tx, rest) = away_from_rest();
    tx.send(Command::ReleaseAll).unwrap();
    run(&mut c, 0.5);
    let board = c.bus.take();
    c.lose_board();
    assert!(!c.rest_when_back);
    c.bus = board;
    c.after_connect();
    run(&mut c, 3.0);
    assert!((1..=6u8).all(|id| !c.holding(id)), "it is still free");
    assert!(!at_rest(&mut c, &rest));
}

#[test]
fn a_dance_that_loses_the_board_goes_on_when_the_board_is_back() {
    let (mut c, tx, rest) = ready_to_dance();
    let facing = turn_base(&mut c, &tx, 1, 0.55);
    tx.send(Command::Dance(true)).unwrap();
    run(&mut c, 9.0);
    let board = c.bus.take();
    c.lose_board();
    assert!(c.dance_when_back && !dancing(&c));
    assert!(said(
        &c,
        "The dance is still switched on: it goes on as soon as the board is back."
    ));
    c.publish();
    let shown = c.shared.lock().unwrap().dancing.clone();
    assert_eq!(
        shown.as_deref(),
        Some("Hip-hop  ·  waiting for the board"),
        "the latch still shows on"
    );
    c.bus = board;
    c.after_connect();
    run(&mut c, 1.0);
    assert!(dancing(&c) && !c.dance_when_back, "it is dancing again");
    assert!(said(&c, "The board is answering again: the dance goes on."));
    run(&mut c, 5.0);
    let (centre, lo, hi) = base_swing(&mut c, 36.0);
    assert!(deg(hi - lo) > 30.0, "really dancing");
    assert!(
        deg((centre - facing).abs()) <= 8.0,
        "and facing the way it was: {:.0}° off",
        deg(centre - facing)
    );

    // Switched off while the board is away: no dance when it is back, the arm goes to rest.
    let board = c.bus.take();
    c.lose_board();
    tx.send(Command::Dance(false)).unwrap();
    run_without_board(&mut c);
    assert!(!c.dance_when_back && c.rest_when_back);
    c.bus = board;
    c.after_connect();
    run(&mut c, 10.0);
    assert!(!dancing(&c) && at_rest(&mut c, &rest));
}

/// Take what was sent, with no board to tick.
fn run_without_board(c: &mut Controller) {
    while let Ok(cmd) = c.rx.try_recv() {
        if let Err(e) = c.handle(cmd) {
            c.log(&e.to_string(), true);
        }
    }
}

#[test]
fn a_fault_moves_nothing_that_is_free_or_stopped() {
    // A free arm: a servo that vanishes powers nothing up.
    let (mut c, tx, _rest) = away_from_rest();
    tx.send(Command::ReleaseAll).unwrap();
    run(&mut c, 0.5);
    sim(&mut c).servo(5).id = 99;
    run(&mut c, 2.0);
    assert!((1..=6u8).all(|id| !c.holding(id)), "nothing is powered");
    assert!(said(&c, "wrist_roll stopped answering (its cable, or the servo power). Nothing that is being held can be driven, so nothing moves."));

    // One joint held, the others free: only the held one goes to rest.
    let (mut c, tx, rest) = away_from_rest();
    tx.send(Command::ReleaseAll).unwrap();
    run(&mut c, 0.3);
    tx.send(Command::Torque { id: 4, on: true }).unwrap();
    run(&mut c, 0.3);
    sim(&mut c).servo(5).id = 99;
    run(&mut c, 6.0);
    assert!(c.holding(4) && (sim(&mut c).servo(4).shaft - rest[3]).abs() <= 30.0);
    assert!(
        [1u8, 2, 3, 6].iter().all(|id| !c.holding(*id)),
        "the free joints stay free"
    );

    // A stopped arm stays exactly where it is, whatever fails, and after the stop is cleared too.
    let (mut c, tx, rest) = away_from_rest();
    tx.send(Command::Estop(true)).unwrap();
    run(&mut c, 0.3);
    sim(&mut c).servo(1).id = 99;
    run(&mut c, 2.0);
    sim(&mut c).servo(99).id = 1;
    run(&mut c, 2.0);
    assert!(
        !c.is_resting() && !at_rest(&mut c, &rest),
        "stopped means stopped"
    );
    assert!(said(&c, "The arm is stopped, so it stays where it is."));
    let here = sim(&mut c).servo(4).shaft;
    tx.send(Command::Estop(false)).unwrap();
    run(&mut c, 3.0);
    assert!(
        (sim(&mut c).servo(4).shaft - here).abs() <= 4.0,
        "nothing moves after the stop is cleared"
    );
}

#[test]
fn losing_the_leader_arm_sends_the_follower_to_rest() {
    let (mut c, tx) = held(true);
    tx.send(Command::SetMode(Mode::Teleop)).unwrap();
    run(&mut c, 0.1);
    sim(&mut c).move_by_hand(8, (CENTRE + 500) as f32);
    run(&mut c, 2.0);
    assert!((pos(&c, 2) - (CENTRE + 500)).abs() <= 8);
    c.lose_leader("unplugged");
    assert!(c.mode == Mode::Keyboard && c.is_resting());
    assert!(said(&c, "Leader arm lost (unplugged); reconnect it. Leader arm mode is off; press L to go back to it. Going back to rest: 6 joints together."));
    run(&mut c, 6.0);
    for id in 1..=6u8 {
        let target = c.rest_targets().iter().find(|t| t.0 == id).unwrap().1;
        assert!((pos(&c, id) - target).abs() <= 8, "joint {id} is at rest");
    }
}

// -- spray -----------------------------------------------------------------------------------

fn spraying(c: &Controller) -> Option<String> {
    match &c.program {
        Program::Spray(s) => Some(s.figure()),
        _ => None,
    }
}

/// Where the tool is, as the program's model of the arm has it, from where the servos now read:
/// forwards and to the left of the base's axis, up from the foot of the arm (metres); and how far
/// the tool is tilted down from level (degrees).
fn tool_at(c: &Controller, g: &super::spray::Geometry) -> (f32, f32, f32, f32) {
    let angle = |scale: &super::spray::Scale| scale.degrees(pos(c, scale.id) as f32);
    let (shoulder, elbow, wrist) = (angle(&g.shoulder), angle(&g.elbow), angle(&g.wrist));
    let (r, z) = super::spray::tip_at(
        shoulder.to_radians(),
        elbow.to_radians(),
        wrist.to_radians(),
    );
    let turn = angle(&g.base).to_radians(); // positive to the right
    (r * turn.cos(), -r * turn.sin(), z, shoulder + elbow + wrist)
}

/// One leg of a spray as it was run. Places are metres forwards, to the left and up.
struct Ran {
    name: String,
    seconds: f32,
    /// Where every joint read at the end of it, and how far each moved during it (counts).
    end: [f32; 6],
    moved: [f32; 6],
    /// The least and the most of each of the three during it, and where it ended.
    least: [f32; 3],
    most: [f32; 3],
    tool: [f32; 3],
    /// The furthest the tool was from its circle about the thing (metres), from the tip it should
    /// have at its height (degrees),
    /// and the furthest any of the four joints that carry it was behind its setpoint (degrees).
    off_circle: f32,
    tilt: f32,
    behind: f32,
}

impl Ran {
    /// How far the tool strayed in each of the three during the leg.
    fn strayed(&self) -> [f32; 3] {
        [
            self.most[0] - self.least[0],
            self.most[1] - self.least[1],
            self.most[2] - self.least[2],
        ]
    }
}

/// From how high to how high the strokes go on a thing, when so much of it is painted: the turns
/// at the top and the bottom are kept within the height the arm reaches.
fn painted(thing: &super::spray::Thing, share: f32) -> (f32, f32) {
    let middle = (thing.low + thing.high) / 2.0;
    let tall = (thing.high - thing.low) * share - 0.03;
    (middle - tall / 2.0, middle + tall / 2.0)
}

/// How far a place is from the tool's path round the thing, seen from above (metres).
fn off_its_path(thing: &super::spray::Thing, x: f32, y: f32) -> f32 {
    (0..2880)
        .map(|i| {
            let p = thing.point(i as f32 / 8.0, 0.0);
            (p[0] - x).hypot(p[1] - y)
        })
        .fold(f32::MAX, f32::min)
}

/// Run until what the spray says it is doing changes (or it ends), and say how that leg went.
fn run_leg(c: &mut Controller, g: &super::spray::Geometry, thing: &super::spray::Thing) -> Ran {
    let name = spraying(c).unwrap_or_default();
    let from: Vec<f32> = (1..=6u8).map(|id| pos(c, id) as f32).collect();
    let mut moved = [0.0f32; 6];
    let (mut least, mut most) = ([f32::MAX; 3], [f32::MIN; 3]);
    let (mut off_circle, mut tilt, mut behind) = (0.0f32, 0.0f32, 0.0f32);
    let mut seconds = 0.0;
    let stroke = name.contains("across")
        || name.contains("up and down")
        || name.contains("along")
        || name.contains("down a row");
    while spraying(c).as_deref() == Some(name.as_str()) {
        assert!(seconds < 60.0, "stuck on {name}");
        run(c, TICK_S);
        seconds += TICK_S;
        for (i, id) in (1..=6u8).enumerate() {
            moved[i] = moved[i].max((pos(c, id) as f32 - from[i]).abs());
        }
        let (x, y, z, leaning) = tool_at(c, g);
        for (k, at) in [x, y, z].into_iter().enumerate() {
            least[k] = least[k].min(at);
            most[k] = most[k].max(at);
        }
        if stroke {
            off_circle = off_circle.max(off_its_path(thing, x, y));
            // (How far the tool is from the tip it should have at that height.)
            tilt = tilt.max((leaning - super::spray::lean_at(z)).abs());
            for id in 1..=4u8 {
                behind = behind.max(deg((c.joints[&id].axis.pos - pos(c, id) as f32).abs()));
            }
        }
    }
    let mut end = [0.0f32; 6];
    for (i, id) in (1..=6u8).enumerate() {
        end[i] = pos(c, id) as f32;
    }
    let (x, y, z, _) = tool_at(c, g);
    Ran {
        name,
        seconds,
        end,
        moved,
        least,
        most,
        tool: [x, y, z],
        off_circle,
        tilt,
        behind,
    }
}

#[test]
fn the_model_of_the_arm_is_the_published_one_and_works_both_ways() {
    use super::spray::{angles_for, tip_at};
    // With every joint in the middle of its travel the tool is level, 35 cm out and 23 cm up.
    let (r, z) = tip_at(0.0, 0.0, 0.0);
    assert!(
        (r - 0.3526).abs() < 0.001 && (z - 0.2265).abs() < 0.001,
        "{r} {z}"
    );
    // Shoulder, elbow and wrist each turn what is beyond them forwards and down.
    let lean = tip_at(10f32.to_radians(), 0.0, 0.0);
    assert!(lean.0 > r && lean.1 < z);
    assert!(tip_at(0.0, 10f32.to_radians(), 0.0).1 < z);
    assert!(tip_at(0.0, 0.0, 10f32.to_radians()).1 < z);
    // Asked for a place, the angles it gives put the tool there, level, all over where it works.
    for r in [0.24f32, 0.26, 0.28, 0.30, 0.32, 0.34] {
        for z in [0.08f32, 0.16, 0.20, 0.26, 0.30] {
            let (a, b, w) = angles_for(r, z).unwrap_or_else(|| panic!("{r} {z} is in reach"));
            let at = tip_at(a, b, w);
            assert!(
                (at.0 - r).abs() < 0.0005 && (at.1 - z).abs() < 0.0005,
                "{r} {z}: {at:?}"
            );
            assert!((a + b + w).abs() < 1e-4, "the tool is level");
        }
    }
    assert!(
        angles_for(0.60, 0.20).is_none(),
        "and it says so when a place is out of reach"
    );
}

#[test]
fn the_spray_paints_the_front_then_goes_round_the_left_and_the_right_the_same_every_loop() {
    // Wherever it stands when it is switched on (here: well away from rest), it goes to rest first.
    let (mut c, tx, rest) = away_from_rest();
    let (g, notes) = c.spray_geometry().unwrap();
    assert!(notes.is_empty(), "{notes:?}");
    assert!(
        g.base.sense > 0.0 && g.shoulder.sense > 0.0 && g.elbow.sense > 0.0,
        "read off the rest pose: {g:?}"
    );
    // The thing is the biggest the arm can take the tool round, and as high as it reaches.
    let thing = g.thing_for_sweep().expect("it can go round something");
    let (low, high) = painted(&thing, 1.0);
    let tall = high - low;
    // The hand shows what it is doing: the roll at the angles chosen for the two sides, and the
    // gripper shut where it rests and open at the angle chosen for that.
    let (hand, hand_notes) = c.spray_hand();
    assert!(hand_notes.is_empty(), "{hand_notes:?}");
    let (roll, turned) = hand.roll.expect("it has a roll");
    let (grip, shut, open) = hand.grip.expect("it has a gripper");
    let shows = |id: u8, at: i32| c.config.find(id).unwrap().degrees_of(at);
    assert!(
        (shows(roll, turned[1]) - 70.8).abs() < 0.2 && (shows(roll, turned[2]) + 122.9).abs() < 0.2,
        "the roll at the left and at the right: {:.1}° and {:.1}°",
        shows(roll, turned[1]),
        shows(roll, turned[2])
    );
    assert!(
        (shows(grip, open) - 46.0).abs() < 1.5 && deg((open - shut) as f32).abs() > 40.0,
        "the gripper open: {:.1}°",
        shows(grip, open)
    );
    println!("the tool's path is {:.1} cm wide and {:.1} cm deep round a thing {:.1} cm out; strokes from {:.1} to {:.1} cm up", thing.radius * thing.wide * 200.0, thing.radius * 200.0, thing.centre() * 100.0, low * 100.0, high * 100.0);
    assert!(
        thing.radius * thing.wide >= 0.19
            && tall >= 0.13
            && thing.low >= 0.079
            && thing.high <= 0.291,
        "{thing:?}"
    );
    tx.send(Command::Spray(true)).unwrap();
    run(&mut c, 0.05);
    assert_eq!(spraying(&c).as_deref(), Some("loop 1  ·  to rest"));
    assert!(said(&c, "Spraying: the front, the left side, the right side, then rest; 12 strokes across and 12 up and down at each, until it is switched off. Space stops it dead."));
    assert!(said(
        &c,
        "Spray: the base swings 38° either way of the front; the tool's path round the thing is "
    ));
    // Nothing in the whole loop asks the tool for more than its pace, or a joint for more speed
    // than it is allowed or to change speed harder than it should.
    let ((pace, share, hardest), (evenly, at_the_ends)) = match &c.program {
        Program::Spray(spray) => spray.asked_and_evenness(),
        _ => unreachable!(),
    };
    println!("the plans ask the tool for {:.3} m/s at most, a joint for {:.0} % of its speed and {hardest:.0} °/s² at most; over the middle half of a stroke at the front the tool never goes slower than {:.0} % of its pace, and at the ends of one it is down to {:.0} %", pace, share * 100.0, evenly * 100.0, at_the_ends * 100.0);
    assert!(
        pace <= 0.25 * 1.02 && pace >= 0.2 && share <= 1.05 && hardest <= 500.0 * 1.35,
        "{pace} {share} {hardest}"
    );
    // Over the middle of the work it keeps its pace. It turns round within its own place (the
    // road over one place does not run over another), so towards each end of a stroke it
    // loses speed for the turn, gradually, and picks it up again after it.
    assert!(
        evenly >= 0.97 && at_the_ends >= 0.25,
        "{evenly} {at_the_ends}"
    );
    let first = run_leg(&mut c, &g, &thing);
    assert!(
        first.name.ends_with("to rest") && at_rest(&mut c, &rest),
        "it starts from rest"
    );

    let mut loops: Vec<Vec<Ran>> = Vec::new();
    for round in 1..=3 {
        let mut legs: Vec<Ran> = Vec::new();
        loop {
            let leg = run_leg(&mut c, &g, &thing);
            let last = leg.name.ends_with("back to rest");
            assert!(
                leg.name.starts_with(&format!("loop {round}  ·  ")),
                "{}",
                leg.name
            );
            legs.push(leg);
            if last {
                break;
            }
        }
        assert!(at_rest(&mut c, &rest), "loop {round} ends at rest");
        loops.push(legs);
    }
    // The order of a loop: the front, then the left side, then the right. At each: getting there,
    // the gripper opening, twelve strokes across with a turn down a row between them, then
    // twelve up and down with a turn along between them, the gripper shutting. Then back to rest.
    let names: Vec<String> = loops[0]
        .iter()
        .map(|l| l.name.trim_start_matches("loop 1  ·  ").to_string())
        .collect();
    let mut expected: Vec<String> = Vec::new();
    for place in ["front", "left side", "right side"] {
        expected.push(format!("{place}  ·  getting there"));
        expected.push(format!("{place}  ·  opening the gripper"));
        for n in 1..=12 {
            expected.push(format!("{place}  ·  across {n} of 12"));
            if n < 12 {
                expected.push(format!("{place}  ·  down a row"));
            }
        }
        for n in 1..=12 {
            expected.push(format!("{place}  ·  up and down {n} of 12"));
            if n < 12 {
                expected.push(format!("{place}  ·  along"));
            }
        }
        expected.push(format!("{place}  ·  closing the gripper"));
    }
    expected.push("back to rest".into());
    assert_eq!(names, expected);

    let of = |place: &str, what: &str| -> Vec<&Ran> {
        loops[0]
            .iter()
            .filter(|l| l.name.contains(&format!("{place}  ·  {what}")))
            .collect()
    };
    // How far off its path the tool ever was, how far from the tip it should have, how far behind.
    let (mut astray, mut leaning, mut behind) = (0.0f32, 0.0f32, 0.0f32);
    for (place, (left, right)) in ["front", "left side", "right side"]
        .into_iter()
        .zip(super::spray::ARCS_DEG)
    {
        let sheet = super::spray::Sheet::new(thing, left, right);
        // Where a place meets its neighbour a stroke stops 1.5 cm short of the edge, to turn
        // within its own place; at the outer ends of the path it runs to the edge.
        let (lo, hi) = (
            if place == "left side" { 0.0 } else { 0.015 },
            sheet.across - if place == "right side" { 0.0 } else { 0.015 },
        );
        // Across: along the path about the thing at its row's height, from one end of the place
        // to the other.
        let across = of(place, "across");
        for (n, leg) in across.iter().enumerate() {
            let row = high - tall * n as f32 / 11.0;
            let off = leg
                .off_circle
                .max((leg.most[2] - row).abs())
                .max((leg.least[2] - row).abs());
            astray = astray.max(off);
            assert!(
                off <= 0.006,
                "{}: round the thing at its row: {:.1} mm off",
                leg.name,
                off * 1000.0
            );
            // From the top-left: the odd strokes go to the right edge, the even ones back to the left.
            let edge = sheet.point((if n % 2 == 0 { hi } else { lo }, row));
            assert!(
                (leg.tool[0] - edge[0]).hypot(leg.tool[1] - edge[1]) <= 0.01,
                "{}: from edge to edge: ends at {:?}, for {edge:?}",
                leg.name,
                leg.tool
            );
            let _ = (left, right);
        }
        // Down a row: on past the edge of the place and back, on the same path about the thing,
        // a row lower at the end of it. A few centimetres beyond at the most.
        for leg in of(place, "down a row") {
            let s = leg.strayed();
            astray = astray.max(leg.off_circle);
            assert!(
                leg.off_circle <= 0.006
                    && (s[2] - tall / 11.0).abs() <= 0.006
                    && s[0].hypot(s[1]) <= 0.07,
                "{}: round and down a row: {s:?}, {:.1} mm off the path",
                leg.name,
                leg.off_circle * 1000.0
            );
        }
        // Up and down: a straight upright line the whole height, the base standing still, one
        // column after another from the edge where the strokes across ended, evenly spaced.
        let up_down = of(place, "up and down");
        for (n, leg) in up_down.iter().enumerate() {
            let s = leg.strayed();
            let off = s[0].max(s[1]).max(leg.off_circle);
            astray = astray.max(off);
            assert!(
                off <= 0.006,
                "{}: a straight line up or down: {:.1} mm off",
                leg.name,
                off * 1000.0
            );
            assert!(
                deg(leg.moved[0]) <= 1.0,
                "{}: the base stands still: {:.1}°",
                leg.name,
                deg(leg.moved[0])
            );
            let end = if n % 2 == 0 { high } else { low };
            assert!(
                (leg.tool[2] - end).abs() <= 0.006 && (s[2] - tall).abs() <= 0.012,
                "{}: the whole height: ends {:.1} cm up, having gone {:.1} cm",
                leg.name,
                leg.tool[2] * 100.0,
                s[2] * 100.0
            );
            let column = sheet.point((lo + (hi - lo) * n as f32 / 11.0, end));
            assert!(
                (leg.tool[0] - column[0]).hypot(leg.tool[1] - column[1]) <= 0.006,
                "{}: in its column: at {:?} for {column:?}",
                leg.name,
                leg.tool
            );
        }
        // Along: a turn beyond the top or the bottom and back, to the next column.
        for leg in of(place, "along") {
            astray = astray.max(leg.off_circle);
            assert!(
                leg.off_circle <= 0.006 && leg.strayed()[2] <= 0.021,
                "{}: round and along: {:.1} mm off the path, {:.1} mm up or down",
                leg.name,
                leg.off_circle * 1000.0,
                leg.strayed()[2] * 1000.0
            );
        }
        for leg in loops[0]
            .iter()
            .filter(|l| l.name.contains(place) && !l.name.contains("getting there"))
        {
            leaning = leaning.max(leg.tilt);
            behind = behind.max(leg.behind);
        }
    }
    // The hand: at every place the gripper is shut on the way there, opens before the first
    // stroke, stays open through every stroke and every turn, and shuts after the last; and the
    // roll is as it rests at the front, and at its chosen angle at either side.
    for (index, place) in ["front", "left side", "right side"].into_iter().enumerate() {
        let near = |at: f32, wanted: i32| (at - wanted as f32).abs() <= 15.0;
        for leg in loops[0]
            .iter()
            .filter(|l| l.name.contains(&format!("{place}  ·  ")))
        {
            let moving = !leg.name.contains("gripper") && !leg.name.contains("getting there");
            let wanted = if leg.name.contains("getting there") || leg.name.contains("closing") {
                shut
            } else {
                open
            };
            assert!(
                near(leg.end[5], wanted),
                "{}: the gripper is {}: at {} for {wanted}",
                leg.name,
                if wanted == open { "open" } else { "shut" },
                leg.end[5]
            );
            assert!(
                near(leg.end[4], turned[index]),
                "{}: the hand is turned for the {place}: at {} for {}",
                leg.name,
                leg.end[4],
                turned[index]
            );
            if moving {
                assert!(
                    deg(leg.moved[4]) <= 1.0 && deg(leg.moved[5]) <= 1.0,
                    "{}: the hand keeps still while it sprays",
                    leg.name
                );
            }
        }
    }
    let last = loops[0].last().unwrap();
    assert!(
        (last.end[5] - shut as f32).abs() <= 15.0 && (last.end[4] - turned[0] as f32).abs() <= 15.0,
        "back at rest the gripper is shut and the hand as it rests"
    );
    // The front is square in front of the thing; the left side is round to its left, out beside
    // it; the right side the mirror of that. Left first.
    let where_ = |place: &str| -> (f32, f32) {
        let legs = of(place, "across");
        let n = legs.len() as f32;
        (
            legs.iter().map(|l| l.tool[0]).sum::<f32>() / n,
            legs.iter().map(|l| l.tool[1]).sum::<f32>() / n,
        )
    };
    let (front, left, right) = (where_("front"), where_("left side"), where_("right side"));
    assert!(
        front.1.abs() < 0.01 && front.0 < thing.near + 0.03,
        "the front: {front:?}"
    );
    assert!(
        left.1 > 0.10 && left.0 > front.0 + 0.005,
        "the left side is to the left and further out: {left:?}"
    );
    assert!(
        (right.1 + left.1).abs() < 0.01 && (right.0 - left.0).abs() < 0.01,
        "the right side mirrors it: {right:?}"
    );
    // On this arm the base counts up to the right: at the left side it reads lower than at the front.
    assert!(of("left side", "across")[0].end[0] < of("front", "across")[0].end[0]);
    // The whole arm works at it.
    let mut swing = [(f32::MAX, f32::MIN); 4];
    for leg in &loops[0] {
        if leg.name.contains("across") || leg.name.contains("up and down") {
            for (j, s) in swing.iter_mut().enumerate() {
                *s = (s.0.min(leg.end[j]), s.1.max(leg.end[j]));
            }
        }
    }
    let swing: Vec<f32> = swing.iter().map(|s| deg(s.1 - s.0)).collect();

    // Consistency: every loop is the same loop. Leg for leg, the joints end in the same places (to
    // within a degree) and the legs take the same time (to within a tenth of a second).
    let mut worst_place = 0.0f32;
    let mut worst_time = 0.0f32;
    for other in &loops[1..] {
        assert_eq!(other.len(), loops[0].len());
        for (a, b) in loops[0].iter().zip(other.iter()) {
            for j in 0..6 {
                worst_place = worst_place.max(deg((a.end[j] - b.end[j]).abs()));
            }
            worst_time = worst_time.max((a.seconds - b.seconds).abs());
        }
    }
    let laps: Vec<f32> = loops
        .iter()
        .map(|l| l.iter().map(|x| x.seconds).sum())
        .collect();
    let stroke = of("front", "across")[0].seconds;
    let turn = of("front", "down a row")[0].seconds;
    let upright = loops[0]
        .iter()
        .filter(|l| l.name.contains("up and down"))
        .map(|l| l.seconds)
        .fold(0.0f32, f32::max);
    println!("{} pieces a loop; loops take {laps:.2?} s; a stroke across takes {stroke:.2} s, the turn after it {turn:.2} s, the slowest up or down {upright:.2} s; worst difference between loops: {worst_place:.2}° in place, {worst_time:.2} s in a piece; the tool is never more than {:.1} mm off its path, {leaning:.1}° from the tip it should have, a joint never more than {behind:.1}° behind; swings {swing:.0?}", loops[0].len(), astray * 1000.0);
    assert!(
        leaning <= 2.5,
        "the tool keeps the tip it should have at every height: {leaning:.1}°"
    );
    assert!(
        behind <= 5.0,
        "the joints keep up with their strokes: {behind:.1}° behind at the worst"
    );
    assert!(
        swing[0] >= 70.0 && swing[1] >= 65.0 && swing[2] >= 85.0 && swing[3] >= 75.0,
        "the whole arm works: {swing:.0?}"
    );
    assert!(
        worst_place <= 1.0,
        "the same places every loop: {worst_place:.2}°"
    );
    assert!(
        worst_time <= 0.12,
        "the same time every loop: {worst_time:.2} s"
    );
    assert!(
        laps.iter().all(|l| (l - laps[0]).abs() <= 0.3),
        "a loop always takes as long: {laps:?}"
    );

    // Keys do not drive it, nor end it; nor does the window going.
    tx.send(Command::Jog {
        id: 3,
        direction: 1,
    })
    .unwrap();
    run(&mut c, 0.3);
    assert!(
        spraying(&c).is_some() && said(&c, "The arm is spraying, so the keys are not driving it.")
    );
    tx.send(Command::Jog {
        id: 3,
        direction: 0,
    })
    .unwrap();
    for _ in 0..400 {
        run(&mut c, 0.05);
        c.run_watchdog();
    }
    assert!(spraying(&c).is_some(), "it goes on with the window gone");
    // Switched off part of the way through: straight back to rest, and the joints have their usual
    // ramp again.
    tx.send(Command::Spray(false)).unwrap();
    run(&mut c, 9.0);
    assert!(spraying(&c).is_none() && at_rest(&mut c, &rest));
    assert!(said(&c, "Spray switched off. Going back to rest."));
    assert!(c
        .joints
        .values()
        .all(|j| (j.axis.accel - counts(ACCEL_DEG_S2)).abs() < 1.0));
    assert!(c
        .joints
        .values()
        .all(|j| !matches!(j.axis.drive, Drive::Follow { .. })));
}

/// Run the spray until what it says it is doing has this in it; the names it went through.
fn spray_until(c: &mut Controller, what: &str) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    let mut t = 0.0;
    loop {
        let doing =
            spraying(c).unwrap_or_else(|| panic!("it stopped spraying before {what}: {seen:?}"));
        if seen.last() != Some(&doing) {
            seen.push(doing.clone());
        }
        if doing.contains(what) {
            return seen;
        }
        assert!(t < 400.0, "never got to {what}: {seen:?}");
        run(c, TICK_S);
        t += TICK_S;
    }
}

/// Run the spray to its end; the names it went through.
fn spray_out(c: &mut Controller) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    let mut t = 0.0;
    while let Some(doing) = spraying(c) {
        if seen.last() != Some(&doing) {
            seen.push(doing);
        }
        assert!(t < 600.0, "it never ended: {seen:?}");
        run(c, TICK_S);
        t += TICK_S;
    }
    seen
}

fn spray_briefly(tx: &Sender<Command>, strokes: usize, coats: u32) {
    tx.send(Command::SpraySettings {
        strokes,
        size: 2,
        speed: 2,
        coats,
        swap_sides: false,
        swap_updown: false,
        pan_from: -35.5,
        pan_to: 40.0,
        roll_left: 70.8,
        roll_right: -122.9,
        grip_open: 46.0,
    })
    .unwrap();
    tx.send(Command::Spray(true)).unwrap();
}

#[test]
fn a_motor_that_lets_go_makes_the_spray_wait_and_take_up_again_at_the_pass_it_was_on() {
    let (mut c, tx, rest) = ready_to_dance();
    let (g, _) = c.spray_geometry().unwrap();
    let thing = g.thing_for_sweep().unwrap();
    let (low, high) = painted(&thing, 1.0);
    spray_briefly(&tx, 4, 1);
    run(&mut c, 0.05);
    // Part of the way along the third stroke across at the front, the shoulder lets go.
    spray_until(&mut c, "front  ·  across 3 of 4");
    run(&mut c, 0.2);
    let (_, y_then, _, _) = tool_at(&c, &g);
    sim(&mut c).write(2, REG_TORQUE_ENABLE, &[0]).unwrap();
    let seen = spray_until(&mut c, "waiting for shoulder_lift");
    assert!(seen.len() <= 3, "{seen:?}");
    assert!(said(&c, "shoulder_lift let go while spraying (front  ·  across 3 of 4). The spray stays on: it waits for it, then takes up again where that pass began."));
    // It is held again by itself, and the spray says so and goes on: the gripper shuts, the arm
    // goes back to where the third stroke began, the gripper opens, and the stroke is done again.
    let seen = spray_until(&mut c, "front  ·  across 4 of 4");
    let after: Vec<&str> = seen
        .iter()
        .skip_while(|n| n.contains("waiting"))
        .map(|n| n.as_str())
        .collect();
    assert_eq!(
        after,
        vec![
            "front  ·  closing the gripper",
            "front  ·  going back to across 3 of 4",
            "front  ·  opening the gripper",
            "front  ·  across 3 of 4",
            "front  ·  down a row",
            "front  ·  across 4 of 4",
        ],
        "{seen:?}"
    );
    assert!(
        c.holding(2)
            && said(
                &c,
                "Everything is answering and held again: the spray goes on"
            )
    );
    // Where the third stroke began: at the left edge of the front, on the third row.
    let mut c2 = c;
    let (mut again, tx2, _) = ready_to_dance();
    spray_briefly(&tx2, 4, 1);
    run(&mut again, 0.05);
    spray_until(&mut again, "front  ·  across 3 of 4");
    let begins = tool_at(&again, &g);
    let row = high - (high - low) * 2.0 / 3.0;
    assert!(
        (begins.2 - row).abs() < 0.006 && begins.1 > 0.02 && y_then < begins.1,
        "the third stroke begins at the left, on its row: {begins:?}; it let go at {y_then}"
    );
    // And the loop is finished as if nothing had happened: every pass, once more, in order.
    let rest_of_it = spray_out(&mut c2);
    for wanted in [
        "front  ·  up and down 4 of 4",
        "left side  ·  across 1 of 4",
        "right side  ·  up and down 4 of 4",
        "right side  ·  closing the gripper",
        "back to rest",
    ] {
        assert!(
            rest_of_it.iter().any(|n| n == wanted),
            "{wanted}: {rest_of_it:?}"
        );
    }
    assert!(!rest_of_it
        .iter()
        .any(|n| n.contains("going back") || n.contains("waiting")));
    assert!(said(&c2, "Spray done: one loop. The arm is at rest."));
    assert!(at_rest(&mut c2, &rest));

    // A servo that stops answering altogether is waited for in the same way.
    let (mut c, tx, _rest) = ready_to_dance();
    spray_briefly(&tx, 4, 0);
    run(&mut c, 0.05);
    spray_until(&mut c, "left side  ·  up and down 2 of 4");
    run(&mut c, 0.3);
    sim(&mut c).servo(3).id = 99;
    spray_until(&mut c, "waiting for elbow_flex");
    run(&mut c, 5.0);
    assert!(
        spraying(&c).unwrap().contains("waiting for elbow_flex"),
        "it waits as long as it takes"
    );
    sim(&mut c).servo(99).id = 3;
    let seen = spray_until(&mut c, "left side  ·  up and down 3 of 4");
    assert!(
        seen.iter()
            .any(|n| n == "loop 1  ·  left side  ·  going back to up and down 2 of 4")
            && seen
                .iter()
                .filter(|n| *n == "loop 1  ·  left side  ·  up and down 2 of 4")
                .count()
                == 1,
        "{seen:?}"
    );
}

#[test]
fn a_spray_that_loses_the_board_takes_up_again_at_the_pass_it_was_on_when_the_board_is_back() {
    let (mut c, tx, rest) = ready_to_dance();
    spray_briefly(&tx, 4, 1);
    run(&mut c, 0.05);
    spray_until(&mut c, "left side  ·  across 2 of 4");
    run(&mut c, 0.3);
    // The USB cable comes out.
    let board = c.bus.take();
    c.lose_board();
    assert!(said(&c, "The spray is still switched on: when the board is back it takes up again where the pass it was on began."));
    assert!(matches!(c.program, Program::None) && c.spray_when_back.is_some());
    c.publish();
    {
        let shared = c.shared.lock().unwrap();
        let doing = shared.spraying.clone().expect("the switch stays on");
        assert!(
            doing.contains("left side") && doing.ends_with("waiting for the board"),
            "{doing}"
        );
    }
    // And goes back in: the spray goes on from where the second stroke across began.
    c.bus = board;
    c.after_connect();
    run(&mut c, 1.0);
    assert!(said(&c, "The board is answering again: the spray goes on"));
    assert!(c.spray_when_back.is_none() && !c.rest_when_back);
    let seen = spray_out(&mut c);
    let from = seen
        .iter()
        .position(|n| n.contains("going back to across 2 of 4"))
        .unwrap_or_else(|| panic!("{seen:?}"));
    assert_eq!(seen[from + 1], "left side  ·  opening the gripper");
    assert_eq!(seen[from + 2], "left side  ·  across 2 of 4");
    assert!(seen
        .iter()
        .any(|n| n == "right side  ·  up and down 4 of 4"));
    assert!(said(&c, "Spray done: one loop. The arm is at rest."));
    assert!(at_rest(&mut c, &rest));

    // Switched off while the board is away, it goes to rest when the board is back.
    let (mut c, tx, rest) = ready_to_dance();
    spray_briefly(&tx, 4, 0);
    run(&mut c, 0.05);
    spray_until(&mut c, "front  ·  up and down 1 of 4");
    let board = c.bus.take();
    c.lose_board();
    c.handle(Command::Spray(false)).unwrap();
    assert!(c.spray_when_back.is_none());
    assert!(said(
        &c,
        "Spray switched off. The arm goes to rest when the board is back."
    ));
    c.bus = board;
    c.after_connect();
    run(&mut c, 12.0);
    assert!(spraying(&c).is_none() && at_rest(&mut c, &rest));
}

#[test]
fn the_thing_is_the_biggest_this_arm_can_go_round_with_the_base_swinging_as_far_as_it_is_set_to() {
    use super::spray::{angles_at, lean_at};
    let (mut c, _tx, _rest) = ready_to_dance();
    let (g, notes) = c.spray_geometry().unwrap();
    assert!(notes.is_empty(), "{notes:?}");
    // The base is set to swing from −35.5° to 40°, as its card shows them: the front is half way
    // between, and it swings 37.75° either way of that.
    let base = c.config.find(1).unwrap().clone();
    assert!(
        (base.degrees_of(g.base.at.round() as i32) - 2.25).abs() < 0.2
            && (g.sweep_deg - 37.75).abs() < 0.1,
        "the front at {:.1}°, {:.1}° either way",
        base.degrees_of(g.base.at.round() as i32),
        g.sweep_deg
    );
    // The wider the tool's path for its depth, the further the base turns to either side; and
    // the path chosen is the least wide that takes the base as far as it is set to go.
    let turns: Vec<f32> = [1.0f32, 2.0, 3.0, 5.0]
        .iter()
        .map(|wide| g.thing(*wide).unwrap().base_turns())
        .collect();
    let thing = g.thing_for_sweep().unwrap();
    println!("the base turns {turns:.1?}° either way for paths 1, 2, 3 and 5 times as wide as deep; set to swing {:.1}° it is given a path {:.2} times as wide as deep, {:.1} cm across and {:.1} cm deep, and turns {:.1}°; heights {:.1} to {:.1} cm", g.sweep_deg, thing.wide, thing.radius * thing.wide * 200.0, thing.radius * 200.0, thing.base_turns(), thing.low * 100.0, thing.high * 100.0);
    assert!(turns.windows(2).all(|w| w[0] < w[1] - 2.0), "{turns:?}");
    assert!(
        thing.base_turns() >= g.sweep_deg && thing.base_turns() <= g.sweep_deg + 2.5,
        "it swings as far as it is set to, and hardly further: {:.1}°",
        thing.base_turns()
    );
    // Set to swing less, it is given a narrower path; set to swing further than any path takes
    // it, the widest there is.
    c.config.spray.pan_from = -20.0;
    c.config.spray.pan_to = 20.0;
    let (narrow, _) = c.spray_geometry().unwrap();
    let less = narrow.thing_for_sweep().unwrap();
    assert!(
        less.wide < thing.wide && less.base_turns() >= 20.0 && less.base_turns() <= 22.5,
        "{less:?}"
    );
    c.config.spray.pan_from = -80.0;
    c.config.spray.pan_to = 80.0;
    let (far, _) = c.spray_geometry().unwrap();
    let most = far.thing_for_sweep().unwrap();
    println!("set to swing 80° either way, the widest path there is turns the base {:.1}°: {:.1} cm across, {:.1} cm deep, heights {:.1} to {:.1} cm", most.base_turns(), most.radius * most.wide * 200.0, most.radius * 200.0, most.low * 100.0, most.high * 100.0);
    assert!(
        most.wide > thing.wide
            && most.base_turns() < 80.0
            && most.base_turns() > thing.base_turns(),
        "{most:?}"
    );
    // Angles beyond the base's travel are taken as far as its travel goes, and that is said.
    c.config.spray.pan_from = -170.0;
    c.config.spray.pan_to = 40.0;
    let (clipped, notes) = c.spray_geometry().unwrap();
    assert!(
        notes
            .iter()
            .any(|n| n.contains("The base cannot turn all the way from -170.0° to 40.0°")),
        "{notes:?}"
    );
    assert!(clipped.sweep_deg < 105.0 && clipped.base.at >= clipped.base.room.0);
    c.config.spray.pan_from = -35.5;
    c.config.spray.pan_to = 40.0;
    // Everywhere on the way round it, at every height, is a place the arm has room for: nowhere
    // is a joint asked beyond its travel.
    let reached = |g: &super::spray::Geometry, p: [f32; 3]| -> bool {
        let Some((shoulder, elbow, wrist)) =
            angles_at(p[0].hypot(p[1]), p[2], lean_at(p[2]).to_radians())
        else {
            return false;
        };
        let at = g.pose(p).unwrap();
        (g.shoulder.degrees(at[1]) - shoulder.to_degrees()).abs() < 0.05
            && (g.elbow.degrees(at[2]) - elbow.to_degrees()).abs() < 0.05
            && (g.wrist.degrees(at[3]) - wrist.to_degrees()).abs() < 0.05
    };
    let all_round = |g: &super::spray::Geometry, t: &super::spray::Thing| -> bool {
        super::spray::ARCS_DEG.iter().all(|(left, right)| {
            // (With the room at either edge that the turns between strokes are given.)
            let (left, right) = (left + 10.0, right - 10.0);
            (0..=20).all(|i| {
                let turn = left + (right - left) * i as f32 / 20.0;
                (0..=20)
                    .all(|k| reached(g, t.point(turn, t.low + (t.high - t.low) * k as f32 / 20.0)))
            })
        })
    };
    assert!(all_round(&g, &thing), "{thing:?}");
    // And it is the biggest of its shape: two centimetres bigger is out of reach somewhere. (How
    // high it is painted is not all the arm could reach: the top is kept down.)
    let mut bigger = thing;
    bigger.radius += 0.02;
    assert!(!all_round(&g, &bigger), "{thing:?}");
    assert!(thing.high <= 0.291 && thing.low >= 0.079, "{thing:?}");

    // An arm whose shoulder has less travel goes round a smaller thing, or less high, and still
    // reaches all of it.
    let whole = (thing.high - thing.low) * thing.radius;
    let mut short = g;
    short.shoulder.room.1 = short.shoulder.at + counts(100.0);
    let less = short.thing_for_sweep().unwrap();
    assert!(
        (less.high - less.low) * less.radius < whole && all_round(&short, &less),
        "{less:?} against {thing:?}"
    );
}

#[test]
fn slow_or_fast_small_or_whole_the_strokes_keep_to_their_paths() {
    // (strokes, size, speed): the slowest over the whole thing, and the fastest over the smallest
    // and over the whole of it.
    for (strokes, size, speed) in [(3usize, 2usize, 0usize), (4, 0, 2), (3, 2, 2)] {
        let (mut c, tx, rest) = ready_to_dance();
        let (g, _) = c.spray_geometry().unwrap();
        let whole = g.thing_for_sweep().unwrap();
        let share = super::spray::SPRAY_SIZES[size];
        let thing = super::spray::Thing {
            radius: whole.radius * share,
            ..whole
        };
        tx.send(Command::SpraySettings {
            strokes,
            size,
            speed,
            coats: 1,
            swap_sides: false,
            swap_updown: false,
            pan_from: -35.5,
            pan_to: 40.0,
            roll_left: 70.8,
            roll_right: -122.9,
            grip_open: 46.0,
        })
        .unwrap();
        tx.send(Command::Spray(true)).unwrap();
        run(&mut c, 0.05);
        let (mut astray, mut behind, mut lap, mut quickest) = (0.0f32, 0.0f32, 0.0f32, f32::MAX);
        while spraying(&c).is_some() {
            let leg = run_leg(&mut c, &g, &thing);
            let s = leg.strayed();
            lap += leg.seconds;
            // On the path about the thing all the way; a stroke across at one height, and a
            // stroke up or down straight.
            astray = astray.max(leg.off_circle);
            if leg.name.contains("across") {
                astray = astray.max(s[2]);
                quickest = quickest.min(leg.seconds);
            }
            if leg.name.contains("up and down") {
                astray = astray.max(s[0]).max(s[1]);
            }
            behind = behind.max(leg.behind);
        }
        println!("{strokes} strokes, size {size}, speed {speed}: a loop of {lap:.1} s, a stroke across in {quickest:.2} s, never more than {:.1} mm off its path, {behind:.1}° behind", astray * 1000.0);
        assert!(
            astray <= 0.006,
            "size {size}, speed {speed}: {:.1} mm off its path",
            astray * 1000.0
        );
        // (A joint is told where to be a little ahead of time, by as long as it runs late, so
        // its setpoint leads it at speed. It is never so far ahead that it has to be held back.)
        assert!(
            behind < 8.0,
            "size {size}, speed {speed}: {behind:.1}° behind"
        );
        assert!(at_rest(&mut c, &rest));
    }
}

#[test]
fn a_spray_of_so_many_loops_stops_by_itself_at_rest() {
    let (mut c, tx, rest) = ready_to_dance();
    tx.send(Command::SpraySettings {
        strokes: 2,
        size: 0,
        speed: 2,
        coats: 2,
        swap_sides: false,
        swap_updown: false,
        pan_from: -35.5,
        pan_to: 40.0,
        roll_left: 70.8,
        roll_right: -122.9,
        grip_open: 46.0,
    })
    .unwrap();
    tx.send(Command::Spray(true)).unwrap();
    run(&mut c, 0.05);
    assert_eq!(spraying(&c).as_deref(), Some("loop 1  ·  to rest"));
    c.publish();
    assert!(c.shared.lock().unwrap().spraying.is_some());
    let mut t = 0.0;
    let mut second = false;
    while let Some(doing) = spraying(&c) {
        assert!(t < 300.0);
        second |= doing.starts_with("loop 2");
        run(&mut c, 0.05);
        t += 0.05;
    }
    assert!(second, "there was a second loop");
    assert!(said(
        &c,
        "2 strokes across and 2 up and down at each, 2 loops. Space stops it dead."
    ));
    assert!(said(&c, "Spray done: 2 loops. The arm is at rest."));
    assert!(at_rest(&mut c, &rest));
    run(&mut c, 2.0);
    assert!(
        at_rest(&mut c, &rest) && !c.is_resting(),
        "and it stays there"
    );
    c.publish();
    let shared = c.shared.lock().unwrap();
    assert!(
        shared.spraying.is_none() && shared.spray_station.is_none(),
        "the switch shows off"
    );
}

#[test]
fn an_arm_built_the_other_way_round_is_set_right_by_a_switch() {
    // Left first by default: on an arm whose base counts up to the right, towards lower readings.
    let side_first_visited = |swap: bool| -> f32 {
        let (mut c, tx, _rest) = ready_to_dance();
        tx.send(Command::SpraySettings {
            strokes: 2,
            size: 1,
            speed: 2,
            coats: 0,
            swap_sides: swap,
            swap_updown: false,
            pan_from: -35.5,
            pan_to: 40.0,
            roll_left: 70.8,
            roll_right: -122.9,
            grip_open: 46.0,
        })
        .unwrap();
        tx.send(Command::Spray(true)).unwrap();
        let facing = c.spray_geometry().unwrap().0.base.at;
        let mut t = 0.0;
        loop {
            run(&mut c, 0.05);
            t += 0.05;
            assert!(t < 120.0);
            if spraying(&c)
                .unwrap_or_default()
                .contains("left side  ·  across")
            {
                return pos(&c, 1) as f32 - facing;
            }
        }
    };
    let (usual, swapped) = (side_first_visited(false), side_first_visited(true));
    assert!(
        usual < -40.0 && swapped > 40.0,
        "the switch turns it round: {usual:.0} and {swapped:.0} counts from the front"
    );

    // The shoulder and the elbow are read off the rest pose, and the other switch turns that round.
    let (mut c, tx, _rest) = ready_to_dance();
    let (g, _) = c.spray_geometry().unwrap();
    tx.send(Command::SpraySettings {
        strokes: 8,
        size: 1,
        speed: 0,
        coats: 0,
        swap_sides: false,
        swap_updown: true,
        pan_from: -35.5,
        pan_to: 40.0,
        roll_left: 70.8,
        roll_right: -122.9,
        grip_open: 46.0,
    })
    .unwrap();
    run(&mut c, 0.1);
    let (turned, _) = c.spray_geometry().unwrap();
    assert!(
        g.shoulder.sense > 0.0
            && turned.shoulder.sense < 0.0
            && turned.elbow.sense < 0.0
            && turned.wrist.sense < 0.0
    );
    // The shoulder rests right back: the end of its travel it rests at is a hundred degrees back.
    let cal = c.config.find(2).unwrap().clone();
    assert!(
        (g.shoulder.degrees(cal.min_counts as f32) + 98.0).abs() < 0.5,
        "{}",
        g.shoulder.degrees(cal.min_counts as f32)
    );
    let cal = c.config.find(3).unwrap().clone();
    assert!(
        (g.elbow.degrees(cal.max_counts as f32) - 94.8).abs() < 0.5,
        "{}",
        g.elbow.degrees(cal.max_counts as f32)
    );
}

#[test]
fn the_hand_shows_what_the_spray_is_doing_and_an_arm_without_one_sprays_all_the_same() {
    // The roll is turned to the angle chosen for each side, and the gripper opens to the angle
    // chosen for it: the angles the joints' cards show.
    let (mut c, tx, _rest) = ready_to_dance();
    tx.send(Command::SpraySettings {
        strokes: 2,
        size: 0,
        speed: 2,
        coats: 1,
        swap_sides: false,
        swap_updown: false,
        pan_from: -35.5,
        pan_to: 40.0,
        roll_left: 40.0,
        roll_right: -65.5,
        grip_open: 20.0,
    })
    .unwrap();
    run(&mut c, 0.1);
    assert!(c.config.spray.roll_right == -65.5);
    let (hand, notes) = c.spray_hand();
    assert!(notes.is_empty(), "{notes:?}");
    let (roll, turned) = hand.roll.unwrap();
    let (grip, shut, open) = hand.grip.unwrap();
    let shows = |id: u8, at: i32| c.config.find(id).unwrap().degrees_of(at);
    assert!(
        (shows(roll, turned[1]) - 40.0).abs() < 0.2
            && (shows(roll, turned[2]) + 65.5).abs() < 0.2
            && (shows(grip, open) - 20.0).abs() < 0.2,
        "{turned:?} {open}"
    );
    // At the front the roll is as it rests, and shut is where the gripper rests.
    let rests = |id: u8| c.rest_targets().iter().find(|t| t.0 == id).unwrap().1;
    assert!(turned[0] == rests(roll) && shut == rests(grip));
    let shut_shows = shows(grip, shut);
    // An angle the joint cannot get to is taken as near to it as the joint goes.
    c.config.spray.grip_open = 170.0;
    let (_, _, far) = c.spray_hand().0.grip.unwrap();
    let cal = c.config.find(grip).unwrap().clone();
    assert!(far <= cal.max_counts && far > open, "{far}");
    // Open where it rests, the gripper would not be seen to open: it is left alone, and said.
    c.config.spray.grip_open = shut_shows;
    let (hand, notes) = c.spray_hand();
    assert!(
        hand.grip.is_none() && notes.iter().any(|n| n.contains("is where it rests")),
        "{notes:?}"
    );
    c.config.spray.grip_open = 20.0;

    // An arm whose gripper and roll were never calibrated sprays without the show, and says so.
    for id in [5u8, 6] {
        c.config.find_mut(id).unwrap().calibrated = false;
    }
    let (hand, notes) = c.spray_hand();
    assert!(
        hand.roll.is_none() && hand.grip.is_none() && notes.len() == 2,
        "{notes:?}"
    );
    tx.send(Command::Spray(true)).unwrap();
    run(&mut c, 0.05);
    assert!(said(&c, "Spray: The gripper is not calibrated"));
    let seen = spray_out(&mut c);
    assert!(
        seen.iter()
            .any(|n| n.contains("right side  ·  up and down 2 of 2"))
            && !seen.iter().any(|n| n.contains("gripper")),
        "{seen:?}"
    );
    assert!(said(&c, "Spray done: one loop. The arm is at rest."));
}

#[test]
fn spray_needs_a_calibrated_arm_and_takes_turns_with_the_dance() {
    // Not calibrated: it does not know where the joints are.
    let (mut c, tx) = uncalibrated(STOPS);
    tx.send(Command::HoldAll).unwrap();
    tx.send(Command::Spray(true)).unwrap();
    run(&mut c, 0.3);
    assert!(spraying(&c).is_none());
    assert!(said(&c, "Spraying needs the arm calibrated"));

    // The dance and the spray take the arm from each other; only one is ever on.
    let (mut c, tx, rest) = ready_to_dance();
    tx.send(Command::Dance(true)).unwrap();
    run(&mut c, 5.0);
    tx.send(Command::Spray(true)).unwrap();
    run(&mut c, 2.0);
    assert!(spraying(&c).is_some() && !dancing(&c));
    tx.send(Command::Dance(true)).unwrap();
    run(&mut c, 2.0);
    assert!(spraying(&c).is_none() && dancing(&c));
    tx.send(Command::Dance(false)).unwrap();
    run(&mut c, 9.0);
    assert!(at_rest(&mut c, &rest));
    // Space stops a spray dead where it is.
    tx.send(Command::Spray(true)).unwrap();
    run(&mut c, 12.0);
    tx.send(Command::Estop(true)).unwrap();
    run(&mut c, 1.0);
    assert!(spraying(&c).is_none() && c.estop && !at_rest(&mut c, &rest));
    assert!(c
        .joints
        .values()
        .all(|j| !matches!(j.axis.drive, Drive::Follow { .. })));
}

/// For tuning the paces: how long a loop of twelve strokes each way takes at each of them.
#[test]
#[ignore]
fn print_how_long_a_loop_takes_at_each_pace() {
    for speed in 0..3 {
        let (mut c, tx, _rest) = ready_to_dance();
        tx.send(Command::SpraySettings {
            strokes: 12,
            size: 2,
            speed,
            coats: 1,
            swap_sides: false,
            swap_updown: false,
            pan_from: -35.5,
            pan_to: 40.0,
            roll_left: 70.8,
            roll_right: -122.9,
            grip_open: 46.0,
        })
        .unwrap();
        tx.send(Command::Spray(true)).unwrap();
        run(&mut c, 0.05);
        let mut t = 0.0;
        while spraying(&c).is_some() {
            run(&mut c, 0.05);
            t += 0.05;
        }
        println!("pace {speed}: a loop of {t:.1} s");
    }
}

// -- the picture of the spray ------------------------------------------------------------------

fn spray_now(c: &Controller) -> Option<super::spray::SprayAt> {
    match &c.program {
        Program::Spray(s) => Some(s.now()),
        _ => None,
    }
}

#[test]
fn the_picture_of_the_spray_is_the_sprays_own_layout_with_the_arm_where_its_servos_are() {
    use super::spray::{picture, skeleton, SprayAt};
    let (mut c, tx, _rest) = ready_to_dance();
    spray_briefly(&tx, 4, 1);
    run(&mut c, 0.05);
    let began = std::time::Instant::now();
    let pic = picture(&c.config).unwrap();
    let took = began.elapsed();
    // It is laid out for the arm as the spray takes it to be: three places, two roads over
    // each, and a road is four strokes with the three turns between them, end to end.
    let (g, _) = c.spray_geometry().unwrap();
    assert_eq!(pic.geometry, g);
    assert_eq!(pic.places.len(), 3);
    for place in &pic.places {
        for road in &place.roads {
            assert_eq!(road.stretches.len(), 7);
            assert_eq!(road.stretches.iter().filter(|s| s.stroke).count(), 4);
            for pair in road.stretches.windows(2) {
                let (end, start) = (pair[0].points.last().unwrap(), pair[1].points[0]);
                assert!(
                    (pair[1].from - pair[0].to).abs() < 1e-6
                        && (end.0 - start.0).hypot(end.1 - start.1) < 1e-4,
                    "a stretch begins where the one before it ends"
                );
            }
            assert!((road.stretches.last().unwrap().to - road.length).abs() < 1e-6);
        }
    }
    // On the way to rest the spray is at no place and on no road.
    assert_eq!(
        spray_now(&c),
        Some(SprayAt {
            coat: 1,
            place: None,
            along: None,
            waiting: false
        })
    );
    // All through the front: where the spray says it is, the picture has that point of the road;
    // the tool is close to it; and the arm of the picture is the arm as its servos read.
    spray_until(&mut c, "front  ·  across 1 of 4");
    let (mut furthest, mut worst, mut before) = ([0.0f32; 2], 0.0f32, (0usize, 0.0f32));
    while spraying(&c).is_some_and(|doing| doing.starts_with("front")) {
        let at = spray_now(&c).unwrap();
        assert_eq!(at.place, Some(0));
        if let Some((road, along)) = at.along {
            assert!(
                road > before.0 || (road == before.0 && along >= before.1 - 1e-6),
                "it only goes on: {before:?} then {:?}",
                (road, along)
            );
            before = (road, along);
            furthest[road] = furthest[road].max(along);
            let place = &pic.places[0];
            let mark = place.sheet.point(place.roads[road].at(along).unwrap());
            let (x, y, z, _) = tool_at(&c, &g);
            let drawn = skeleton(g.angles(g.ids().map(|id| pos(&c, id) as f32)))[4];
            assert!(
                (drawn[0] - x).abs() < 1e-4
                    && (drawn[1] - y).abs() < 1e-4
                    && (drawn[2] - z).abs() < 1e-4,
                "the tool is drawn at {drawn:?}; the servos have it at {:?}",
                (x, y, z)
            );
            worst = worst.max(
                ((mark[0] - x).powi(2) + (mark[1] - y).powi(2) + (mark[2] - z).powi(2)).sqrt(),
            );
        }
        run(&mut c, TICK_S);
    }
    println!(
        "the picture is laid out in {:.1} ms; at the fastest pace the tool is at most {:.1} mm from the point of the road it is asked to be at",
        took.as_secs_f32() * 1000.0,
        worst * 1000.0
    );
    for (road, far) in furthest.iter().enumerate() {
        let length = pic.places[0].roads[road].length;
        assert!(
            (far - length).abs() < 0.003,
            "road {road}: {far} of {length}"
        );
    }
    assert!(worst < 0.03, "{worst}");
    assert!(took.as_millis() < 500, "{took:?}");
}

#[test]
fn the_picture_is_drawn_live_and_cheaply_and_says_why_when_there_is_nothing_to_draw() {
    use crate::scene::{Live, Scene};
    let (mut c, tx, _rest) = ready_to_dance();
    spray_briefly(&tx, 12, 1);
    run(&mut c, 0.05);
    spray_until(&mut c, "front  ·  across 3 of 12");
    run(&mut c, 0.3);
    let at = spray_now(&c);
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    crate::theme::apply(&ctx, true);
    let views = c.views.clone();
    let position = |id: u8| views.iter().find(|v| v.id == id).map(|v| v.position);
    let nothing = |_: u8| -> Option<i32> { None };
    let draw = |scene: &mut Scene, config: &ArmConfig, live: &Live, time: f64| -> usize {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 640.0),
            )),
            time: Some(time),
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                scene.show(ui, config, live, egui::vec2(820.0, 520.0), true);
            });
        });
        let shapes = out.shapes.len();
        let _ = ctx.tessellate(out.shapes, out.pixels_per_point);
        shapes
    };
    let mut scene = Scene::default();
    scene.work_out(&c.config);
    let live = Live {
        position: &position,
        at,
        stamp: None,
    };
    let spraying_shapes = draw(&mut scene, &c.config, &live, 0.0);
    // It has kept up: two strokes across the front are painted, and some of the third.
    let road = &crate::controller::picture(&c.config).unwrap().places[0].roads[0];
    let painted = scene.painted(0, 0);
    assert!(
        painted > road.stretches[4].from && painted < road.stretches[4].to,
        "{painted}"
    );
    // A frame of it, laid out and cut into triangles, is a small part of the hundredth of a
    // second there is for one.
    let began = std::time::Instant::now();
    for frame in 0..100 {
        draw(&mut scene, &c.config, &live, frame as f64 * 0.01);
    }
    let each = began.elapsed().as_secs_f32() * 10.0;
    println!("a frame of the picture with the spray on: {spraying_shapes} shapes, {each:.2} ms");
    assert!(spraying_shapes > 150, "{spraying_shapes}");
    assert!(each < 25.0, "{each} ms a frame");
    // With the servos not answering the arm is drawn where it rests; with nothing of the spray,
    // there is no cone and no mark, and so less to draw.
    let quiet = draw(
        &mut scene,
        &c.config,
        &Live {
            position: &nothing,
            at: None,
            stamp: None,
        },
        2.0,
    );
    assert!(
        quiet > 100 && quiet < spraying_shapes,
        "{quiet} and {spraying_shapes}"
    );
    // An arm that is not calibrated has no picture: the reason is written there instead.
    let (bare, _tx) = uncalibrated(STOPS);
    let mut empty = Scene::default();
    empty.work_out(&bare.config);
    let none = draw(
        &mut empty,
        &bare.config,
        &Live {
            position: &nothing,
            at: None,
            stamp: None,
        },
        3.0,
    );
    assert!(none > 0 && none < quiet - 200, "{none} and {quiet}");
}

// -- how closely the tool keeps to the point it is asked to be at ----------------------------------

/// What an arm is like to drive: how stiff its servos are set, and whether it has weight that
/// pulls harder the further out it reaches.
#[derive(Clone, Copy)]
struct Build {
    p_gain: u8,
    heavy: bool,
    /// Its goals go out with a speed while it follows a stroke.
    glide: bool,
}

/// The weight of the arm on its shoulder, elbow and wrist servos as it stands now, as shares of
/// a servo's stall torque: the further out the forearm and the hand are, the harder they pull.
fn weigh(c: &mut Controller, g: &super::spray::Geometry) {
    let at = g.ids().map(|id| sim(c).servo(id).reading() as f32);
    let joints = super::spray::skeleton(g.angles(at));
    let out = |k: usize| joints[k][0].hypot(joints[k][1]);
    let levers = [
        (g.shoulder, (out(3) + out(4)) / 2.0 - out(1), 1.6),
        (g.elbow, (out(3) + out(4)) / 2.0 - out(2), 1.1),
        (g.wrist, (out(4) - out(3)) / 2.0, 0.9),
    ];
    for (scale, lever, per_metre) in levers {
        // The weight turns each joint the way its angle grows (forwards and down); a load above
        // nought pulls a servo towards lower counts.
        sim(c).servo(scale.id).load = -scale.sense * per_metre * lever;
    }
}

/// One loop of the spray on such an arm: for each place, how far the tool was from the point of
/// the road it was asked to be at, on the average and at the most, and the most it was below or
/// above it (metres); and how long the loop took.
fn keeping_to_the_mark(build: Build, speed: usize) -> (Vec<(f32, f32, f32)>, f32) {
    let (places, seconds, _) = keeping_to_the_mark_and_how_roughly(build, speed);
    (places, seconds)
}

/// The same, and how roughly the four servos that carry the tool were driven over the loop: how
/// much their push changed, a second (in shares of all a servo has).
fn keeping_to_the_mark_and_how_roughly(
    build: Build,
    speed: usize,
) -> (Vec<(f32, f32, f32)>, f32, f32) {
    use super::spray::{picture, skeleton};
    let (mut c, tx, _rest) = ready_to_dance();
    c.config.spray.glide = build.glide;
    for id in 1..=4u8 {
        sim(&mut c).servo(id).regs[REG_P_GAIN as usize] = build.p_gain;
    }
    tx.send(Command::SpraySettings {
        strokes: 12,
        size: 2,
        speed,
        coats: 1,
        swap_sides: false,
        swap_updown: false,
        pan_from: -35.5,
        pan_to: 40.0,
        roll_left: 70.8,
        roll_right: -122.9,
        grip_open: 46.0,
    })
    .unwrap();
    tx.send(Command::Spray(true)).unwrap();
    run(&mut c, 0.05);
    let pic = picture(&c.config).unwrap();
    let (g, _) = c.spray_geometry().unwrap();
    let mut sums = [(0.0f32, 0usize, 0.0f32, 0.0f32); 3];
    let mut seconds = 0.0;
    while let Some(at) = spray_now(&c) {
        assert!(seconds < 900.0, "it never ended");
        if let (Some(place), Some((road, along))) = (at.place, at.along) {
            let spot = &pic.places[place];
            let mark = spot.sheet.point(spot.roads[road].at(along).unwrap());
            let tip = skeleton(g.angles(g.ids().map(|id| pos(&c, id) as f32)))[4];
            let off = ((mark[0] - tip[0]).powi(2)
                + (mark[1] - tip[1]).powi(2)
                + (mark[2] - tip[2]).powi(2))
            .sqrt();
            let sum = &mut sums[place];
            sum.0 += off;
            sum.1 += 1;
            sum.2 = sum.2.max(off);
            if (tip[2] - mark[2]).abs() > sum.3.abs() {
                sum.3 = tip[2] - mark[2];
            }
        }
        if build.heavy {
            weigh(&mut c, &g);
        }
        run(&mut c, TICK_S);
        seconds += TICK_S;
    }
    assert!(
        !said(&c, "cannot get to its place") && !said(&c, "let go while spraying"),
        "a joint was given up on, or let go"
    );
    let chatter: f32 = (1..=4u8).map(|id| sim(&mut c).servo(id).chatter).sum();
    assert!(!c.glide_refused, "the gliding was given up");
    (
        sums.iter()
            .map(|s| (s.0 / s.1.max(1) as f32, s.2, s.3))
            .collect(),
        seconds,
        chatter / seconds,
    )
}

#[test]
fn the_tool_keeps_to_its_mark_at_every_place_on_a_soft_or_a_heavy_arm_too() {
    // Before the spray kept to its mark, the tool of the arm as it comes was 4 to 5 mm from the
    // point it was asked to be at on the average and up to 9 at the most (it ran late); set to
    // Smooth, 10 and 18; and an arm with weight on it, set to Smooth, hung 18 to 22 mm off on
    // the average and up to 43 at the sides, where it reaches furthest.
    let allowed = [
        (
            "as it comes",
            Build {
                p_gain: 32,
                heavy: false,
                glide: true,
            },
            1.5,
            4.5,
        ),
        (
            "set to Smooth",
            Build {
                p_gain: 16,
                heavy: false,
                glide: true,
            },
            3.0,
            9.0,
        ),
        (
            "heavy",
            Build {
                p_gain: 32,
                heavy: true,
                glide: true,
            },
            2.5,
            8.0,
        ),
        (
            "heavy and set to Smooth",
            Build {
                p_gain: 16,
                heavy: true,
                glide: true,
            },
            5.0,
            15.0,
        ),
    ];
    for (name, build, mean_mm, most_mm) in allowed {
        let (places, seconds) = keeping_to_the_mark(build, 1);
        for ((mean, most, _), place) in places.iter().zip(["front", "left", "right"]) {
            assert!(
                mean * 1000.0 <= mean_mm && most * 1000.0 <= most_mm,
                "{name}, at the {place}: {:.1} mm on the average, {:.1} at the most",
                mean * 1000.0,
                most * 1000.0
            );
        }
        // And it does not have to be waited for at this pace: the loop takes as long as planned.
        assert!(
            (seconds - 113.3).abs() < 3.0,
            "{name}: a loop of {seconds:.1} s"
        );
    }
    // At the fastest pace a soft, heavy arm cannot keep up everywhere. The plan then waits for
    // it: the loop takes a little longer, the tool stays near its mark, and nothing is given up.
    let (places, seconds) = keeping_to_the_mark(
        Build {
            p_gain: 16,
            heavy: true,
            glide: true,
        },
        2,
    );
    for ((mean, most, _), place) in places.iter().zip(["front", "left", "right"]) {
        assert!(
            mean * 1000.0 <= 8.5 && most * 1000.0 <= 34.0,
            "at the {place}: {:.1} mm on the average, {:.1} at the most",
            mean * 1000.0,
            most * 1000.0
        );
    }
    assert!(seconds > 82.6 && seconds < 102.0, "{seconds}");
}

#[test]
#[ignore]
fn print_how_closely_the_tool_keeps_to_its_mark() {
    for (name, p_gain, heavy) in [
        ("as it comes", 32, false),
        ("set to Smooth", 16, false),
        ("heavy", 32, true),
        ("heavy and set to Smooth", 16, true),
    ] {
        for speed in [0usize, 1, 2] {
            for glide in [false, true] {
                let build = Build {
                    p_gain,
                    heavy,
                    glide,
                };
                let (places, seconds, rough) = keeping_to_the_mark_and_how_roughly(build, speed);
                let line: Vec<String> = places
                    .iter()
                    .zip(["front", "left", "right"])
                    .map(|((mean, most, _), place)| {
                        format!("{place} {:.1}/{:.1}", mean * 1000.0, most * 1000.0)
                    })
                    .collect();
                println!(
                    "{name}, pace {speed}, {}: {seconds:.0} s, rough {rough:.2}; mm avg/max {}",
                    if glide { "gliding" } else { "stepping" },
                    line.join(", ")
                );
            }
        }
    }
}

// -- the stop holds the spray; it does not end it --------------------------------------------------

#[test]
fn the_stop_puts_the_spray_on_hold_and_it_carries_on_from_the_very_place() {
    let (mut c, tx, rest) = ready_to_dance();
    let (g, _) = c.spray_geometry().unwrap();
    spray_briefly(&tx, 4, 1);
    run(&mut c, 0.05);
    // Part of the way along the second stroke across at the front, the stop.
    spray_until(&mut c, "front  ·  across 2 of 4");
    run(&mut c, 0.25);
    let before = spray_now(&c).unwrap();
    let (road, along) = before.along.unwrap();
    let (_, y_then, z_then, _) = tool_at(&c, &g);
    tx.send(Command::Estop(true)).unwrap();
    run(&mut c, 0.6);
    // Stopped dead, a few millimetres on at most; nothing is sprayed and nothing has ended.
    let (_, y_stood, z_stood, _) = tool_at(&c, &g);
    assert!(
        (y_stood - y_then).abs() < 0.012 && (z_stood - z_then).abs() < 0.006,
        "it stood where it was stopped: {y_then} then {y_stood}"
    );
    assert!(matches!(c.program, Program::None) && c.spray_stopped.is_some());
    c.publish();
    {
        let s = c.shared.lock().unwrap();
        assert_eq!(
            s.spraying.as_deref(),
            Some("front  ·  across 2 of 4  ·  on hold")
        );
        // The mark stands where the tool was asked to be when it was stopped.
        let held = s.spray_at.unwrap();
        assert!(held.waiting && held.place == Some(0));
        let (same, there) = held.along.unwrap();
        assert!(
            same == road && (there - along).abs() < 0.004,
            "{along} then {there}"
        );
    }
    assert!(said(&c, "the spray is on hold"));
    // It stays stopped for as long as it is left so. Its settings cannot be changed meanwhile.
    run(&mut c, 3.0);
    let (_, y_later, _, _) = tool_at(&c, &g);
    assert!((y_later - y_stood).abs() < 0.002);
    spray_briefly(&tx, 6, 1);
    run(&mut c, 0.05);
    assert!(said(&c, "The arm is spraying."));
    // The stop cleared: it goes on with the same stroke from there, not from its beginning,
    // not from the first stroke, and not from rest.
    tx.send(Command::Estop(false)).unwrap();
    run(&mut c, 0.05);
    assert_eq!(spraying(&c).as_deref(), Some("front  ·  across 2 of 4"));
    assert!(said(
        &c,
        "The spray carries on from where it was stopped: front  ·  across 2 of 4."
    ));
    let again = spray_now(&c).unwrap().along.unwrap();
    assert!(
        again.0 == road && (again.1 - along).abs() < 0.004,
        "{along} then {again:?}"
    );
    // From there to the end of the loop, as if nothing had been: every stroke that was still
    // to come, once, in order, with no going back and no gripper shut in between.
    let seen = spray_out(&mut c);
    let from = seen
        .iter()
        .position(|s| s.contains("across 2 of 4"))
        .unwrap();
    assert_eq!(
        &seen[from..from + 4],
        &[
            "front  ·  across 2 of 4",
            "front  ·  down a row",
            "front  ·  across 3 of 4",
            "front  ·  down a row"
        ],
        "{seen:?}"
    );
    assert!(
        !seen
            .iter()
            .any(|s| s.contains("going back")
                || s.contains("to rest") && !s.contains("back to rest")),
        "{seen:?}"
    );
    assert_eq!(seen.last().map(String::as_str), Some("back to rest"));
    assert!(at_rest(&mut c, &rest));
}

#[test]
fn a_spray_on_hold_is_ended_by_its_switch_and_stopped_between_strokes_it_goes_on_too() {
    // Stopped while the gripper is opening (a move, not a stroke): cleared, the move is made.
    let (mut c, tx, _rest) = ready_to_dance();
    spray_briefly(&tx, 3, 1);
    run(&mut c, 0.05);
    spray_until(&mut c, "front  ·  opening the gripper");
    run(&mut c, 0.1);
    tx.send(Command::Estop(true)).unwrap();
    run(&mut c, 0.5);
    assert!(c.spray_stopped.is_some());
    tx.send(Command::Estop(false)).unwrap();
    run(&mut c, 0.05);
    let seen = spray_until(&mut c, "front  ·  across 2 of 3");
    assert_eq!(seen[0], "front  ·  opening the gripper", "{seen:?}");
    assert!(seen.contains(&"front  ·  across 1 of 3".to_string()));
    // Stopped again, and this time switched off while stopped: it is over, and nothing moves,
    // then or when the stop is cleared.
    run(&mut c, 0.2);
    tx.send(Command::Estop(true)).unwrap();
    run(&mut c, 0.5);
    let stood: Vec<i32> = (1..=6u8).map(|id| pos(&c, id)).collect();
    tx.send(Command::Spray(false)).unwrap();
    run(&mut c, 0.5);
    assert!(c.spray_stopped.is_none() && said(&c, "The arm stays where it was stopped."));
    tx.send(Command::Estop(false)).unwrap();
    run(&mut c, 2.0);
    assert!(spraying(&c).is_none() && said(&c, "Nothing moves until you ask it to."));
    for (id, was) in (1..=6u8).zip(stood) {
        assert!((pos(&c, id) - was).abs() <= 4, "joint {id} moved");
    }
}

// -- goals that glide ------------------------------------------------------------------------------

#[test]
fn on_a_stroke_the_goals_glide_and_the_servos_are_driven_less_roughly_for_it() {
    let soft = |glide| Build {
        p_gain: 32,
        heavy: false,
        glide,
    };
    let (stepping, _, rough) = keeping_to_the_mark_and_how_roughly(soft(false), 1);
    let (gliding, _, smooth) = keeping_to_the_mark_and_how_roughly(soft(true), 1);
    println!("how much the servos' push changes, a second: {rough:.1} with goals that step, {smooth:.1} with goals that glide");
    assert!(smooth < rough * 0.55, "{smooth} against {rough}");
    // And the tool keeps to its mark as well as it did.
    for (a, b) in stepping.iter().zip(&gliding) {
        assert!(b.0 < a.0 + 0.0005 && b.1 < a.1 + 0.002, "{a:?} then {b:?}");
    }
    // A goal goes out with a speed only while its joint follows a stroke.
    let (mut c, tx, _rest) = ready_to_dance();
    spray_briefly(&tx, 3, 1);
    run(&mut c, 0.05);
    let speed_of = |c: &mut Controller| {
        let regs = &sim(c).servo(1).regs;
        u16::from_le_bytes([
            regs[REG_GOAL_VELOCITY as usize],
            regs[REG_GOAL_VELOCITY as usize + 1],
        ])
    };
    assert_eq!(speed_of(&mut c), 0);
    spray_until(&mut c, "front  ·  across 1 of 3");
    run(&mut c, 0.3);
    assert!(speed_of(&mut c) > 100, "{}", speed_of(&mut c));
    spray_until(&mut c, "front  ·  closing the gripper");
    spray_until(&mut c, "left side  ·  getting there");
    run(&mut c, 0.3);
    assert_eq!(speed_of(&mut c), 0);
}

#[test]
fn servos_that_do_not_glide_as_meant_are_found_out_and_the_goals_step_again() {
    // A firmware that takes a goal's speed to be a tenth of what this program means by it.
    let (mut c, tx, rest) = ready_to_dance();
    for id in 1..=4u8 {
        sim(&mut c).servo(id).speed_unit = 0.1;
    }
    spray_briefly(&tx, 3, 1);
    run(&mut c, 0.05);
    spray_until(&mut c, "front  ·  across 1 of 3");
    let mut seconds = 0.0;
    while !c.glide_refused {
        assert!(seconds < 2.0, "it was not found out");
        run(&mut c, TICK_S);
        seconds += TICK_S;
    }
    assert!(said(
        &c,
        "the servos fell behind when their goals were sent with a speed"
    ));
    // From then on it sprays as it did before there was any gliding, to the end, without
    // giving a joint up; and it does not try again by itself the next time.
    let seen = spray_out(&mut c);
    assert_eq!(seen.last().map(String::as_str), Some("back to rest"));
    assert!(!said(&c, "cannot get to its place") && at_rest(&mut c, &rest));
    assert!(c.gliding.is_empty() && c.glide_refused);
    // Switched on again by hand, it is tried again.
    tx.send(Command::SprayGlide(true)).unwrap();
    run(&mut c, 0.05);
    assert!(!c.glide_refused);
}

#[test]
fn stopped_again_and_again_at_any_moment_the_spray_still_does_its_whole_loop_once() {
    let (mut c, tx, rest) = ready_to_dance();
    spray_briefly(&tx, 3, 1);
    run(&mut c, 0.05);
    // Every stroke of the loop, in the order it is to be done.
    let mut due: Vec<String> = Vec::new();
    for place in ["front", "left side", "right side"] {
        for way in ["across", "up and down"] {
            for n in 1..=3 {
                due.push(format!("{place}  ·  {way} {n} of 3"));
            }
        }
    }
    let mut done: Vec<String> = Vec::new();
    let (mut seconds, mut stops, mut next_stop) = (0.0f32, 0, 0.83f32);
    while let Some(doing) = spraying(&c) {
        assert!(seconds < 400.0, "it never ended, at {doing}: {done:?}");
        if (doing.contains("across") || doing.contains("up and down"))
            && done.last() != Some(&doing)
        {
            done.push(doing);
        }
        if seconds >= next_stop {
            // (At moments that fall anywhere: in a stroke, in a turn, at the end of a road,
            // while the gripper moves, on the way to a place.)
            tx.send(Command::Estop(true)).unwrap();
            run(&mut c, 0.31);
            tx.send(Command::Estop(false)).unwrap();
            stops += 1;
            next_stop = seconds + 0.97 + 0.53 * (stops % 5) as f32;
        }
        run(&mut c, TICK_S);
        seconds += TICK_S;
    }
    println!("stopped {stops} times in a loop of {seconds:.0} s");
    assert!(stops > 20);
    assert_eq!(done, due);
    assert!(!said(&c, "cannot get to its place") && !said(&c, "let go while spraying"));
    assert!(at_rest(&mut c, &rest));
}

// -- each place keeps to itself ---------------------------------------------------------------------

#[test]
fn the_three_places_meet_edge_to_edge_and_no_road_runs_over_another_place() {
    use super::spray::{picture, ARCS_DEG};
    let (c, _tx) = {
        let (c, tx, _rest) = ready_to_dance();
        (c, tx)
    };
    for speed in 0..3 {
        let mut config = c.config.clone();
        config.spray.speed = speed;
        let pic = picture(&config).unwrap();
        // The front meets each side at one line: so far round the thing.
        let line = ARCS_DEG[0].0;
        assert!(ARCS_DEG[1].1 == line && ARCS_DEG[2].0 == -line && ARCS_DEG[0].1 == -line);
        // How near each place's road comes to the line on its own side of it, and whether any
        // point of it, stroke or turn, is over it.
        let mut nearest = [f32::MAX; 4];
        for (index, place) in pic.places.iter().enumerate() {
            for road in &place.roads {
                for stretch in &road.stretches {
                    for point in &stretch.points {
                        let turn = place.sheet.turn(point.0);
                        let inside: Vec<(usize, f32)> = match index {
                            0 => vec![(0, line - turn), (1, turn + line)],
                            1 => vec![(2, turn - line)],
                            _ => vec![(3, -line - turn)],
                        };
                        for (which, by) in inside {
                            nearest[which] = nearest[which].min(by);
                            assert!(
                                by > -0.05,
                                "pace {speed}, place {index}: the tool is {turn:.2}° round, over the line at {line}°"
                            );
                        }
                    }
                }
            }
        }
        // And there is nothing between them either: each comes right up to the line.
        assert!(
            nearest.iter().all(|by| *by < 0.6),
            "pace {speed}: they do not meet: {nearest:?}"
        );
        println!("pace {speed}: the front comes within {:.2}° and {:.2}° of the lines it shares with the sides, the sides within {:.2}° and {:.2}°", nearest[0], nearest[1], nearest[2], nearest[3]);
    }
}

#[test]
fn stopped_within_a_millimetre_of_the_end_of_a_road_it_goes_on_at_once() {
    use super::spray::picture;
    let (mut c, tx, _rest) = ready_to_dance();
    spray_briefly(&tx, 3, 1);
    run(&mut c, 0.05);
    let length = picture(&c.config).unwrap().places[0].roads[0].length;
    spray_until(&mut c, "front  ·  across 3 of 3");
    // The last half millimetre of the strokes across at the front.
    let mut waited = 0.0;
    while spray_now(&c)
        .and_then(|at| at.along)
        .is_none_or(|(road, along)| road != 0 || along < length - 0.0005)
    {
        assert!(waited < 20.0);
        run(&mut c, TICK_S);
        waited += TICK_S;
    }
    tx.send(Command::Estop(true)).unwrap();
    run(&mut c, 0.4);
    tx.send(Command::Estop(false)).unwrap();
    run(&mut c, 0.05);
    // What is left of that road is next to nothing, and is done in next to no time: within a
    // second it is on the strokes up and down. (It used to take a quarter of a minute: the
    // plan for so short a stretch had its speed rounded away.)
    let mut took = 0.0;
    while !spraying(&c)
        .unwrap_or_default()
        .contains("up and down 1 of 3")
    {
        assert!(took < 1.0, "still at {:?}", spraying(&c));
        run(&mut c, TICK_S);
        took += TICK_S;
    }
}

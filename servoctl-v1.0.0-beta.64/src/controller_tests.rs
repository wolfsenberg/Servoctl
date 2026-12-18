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
    // (A motor answering on an ID the arm does not have would be taken for one more joint:
    // this one is as good as gone.)
    c.config.left_out.push(99);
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
    // (The window's own housekeeping is no one asking for anything: it is taken, and is no
    // problem. A new arm's first minutes once had "Problem" in the status bar for it.)
    assert!(c.handle(Command::WindowPace(0.1)).is_ok());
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
    // (The spray's tests were written round a board 9 cm wide and 18 tall, and their numbers
    // are that board's. The panel that comes now has a test of its own.)
    c.config.spray.wide_cm = 9.0;
    c.config.spray.tall_cm = 18.0;
    c.config.spray.strokes = 12;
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
    /// The furthest the tool was from the plane it is carried in, in front of the face (metres),
    /// from the tip it should have at its height (degrees),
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

/// The object as the spray lays it out for this arm, as the arm is set.
fn board_of(c: &Controller) -> super::spray::Board {
    let (g, _) = c.spray_geometry().unwrap();
    super::spray::layout(&g, &c.config.spray).unwrap().board
}

/// Which face of the object a leg of the spray is at, by what the spray says it is doing.
fn face_of(name: &str) -> Option<usize> {
    let what = name
        .split("  ·  ")
        .find(|part| !part.starts_with("object "))?;
    super::spray::STATION_NAMES.iter().position(|s| what == *s)
}

/// Run until what the spray says it is doing changes (or it ends), and say how that leg went.
fn run_leg(c: &mut Controller, g: &super::spray::Geometry, board: &super::spray::Board) -> Ran {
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
            // (How far the tool is from the plane it is carried in, in front of that face.)
            if let Some(face) = face_of(&name) {
                off_circle = off_circle.max((x - board.plane(face)).abs());
            }
            // (How far the tool is from the tip it should have at that height.)
            tilt = tilt.max((leaning - super::spray::lean_at(z)).abs());
            // (How far each joint is from where the plan has it at this moment. Where it is
            // *told* to be is further on than that by design, by as much as it takes for the
            // servo to be where it is wanted: that distance says nothing of how it keeps up.)
            if let super::Program::Spray(spray) = &c.program {
                for off in spray.behind_now() {
                    behind = behind.max(off.abs());
                }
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
fn the_spray_paints_the_four_faces_in_front_and_waits_while_the_object_turns_the_same_every_loop() {
    // Wherever it stands when it is switched on (here: well away from rest), it goes to rest first.
    let (mut c, tx, rest) = away_from_rest();
    let (g, notes) = c.spray_geometry().unwrap();
    assert!(notes.is_empty(), "{notes:?}");
    assert!(
        g.base.sense > 0.0 && g.shoulder.sense > 0.0 && g.elbow.sense > 0.0,
        "read off the rest pose: {g:?}"
    );
    // The object: a board 9 cm wide, 18 tall and 1.2 thick, hung where the arm can paint all of
    // it, its faces in front of the arm one after another.
    let laid = super::spray::layout(&g, &c.config.spray).unwrap();
    assert!(laid.notes.is_empty(), "{:?}", laid.notes);
    let board = laid.board;
    let (low, high) = (board.low, board.high);
    let tall = high - low;
    // The hand shows what it is doing: the roll at the angles chosen for the two sides, and the
    // gripper shut where it rests and open at the angle chosen for that.
    let (hand, hand_notes) = c.spray_hand();
    assert!(hand_notes.is_empty(), "{hand_notes:?}");
    let (roll, turned) = hand.roll.expect("it has a roll");
    let (grip, shut, open) = hand.grip.expect("it has a gripper");
    let shows = |id: u8, at: i32| c.config.find(id).unwrap().degrees_of(at);
    assert!(
        (shows(roll, turned[1]) - 70.8).abs() < 0.2
            && (shows(roll, turned[3]) + 122.9).abs() < 0.2
            && turned[0] == turned[2],
        "the roll at the left side and at the right, and at the back as at the front: {:.1}° and {:.1}°",
        shows(roll, turned[1]),
        shows(roll, turned[3])
    );
    assert!(
        (shows(grip, open) - 46.0).abs() < 1.5 && deg((open - shut) as f32).abs() > 40.0,
        "the gripper open: {:.1}°",
        shows(grip, open)
    );
    println!("the object hangs {:.1} cm out; the tool is carried {:.1} cm out before its front and {:.1} before its sides; strokes from {:.1} to {:.1} cm up; it waits at {:?} while the object turns", board.centre * 100.0, board.plane(0) * 100.0, board.plane(1) * 100.0, low * 100.0, high * 100.0, board.clear());
    assert!(
        (board.wide - 0.09).abs() < 1e-6
            && (board.thick - 0.012).abs() < 1e-6
            && (board.top() - board.bottom() - 0.18).abs() < 1e-4
            && board.bottom() >= 0.079
            && board.top() <= 0.291,
        "{board:?}"
    );
    // The tool is 6 cm off whichever face is towards it; and where it waits, the corners of the
    // object cannot reach it as they come round.
    assert!((board.face(0) - board.plane(0) - 0.06).abs() < 1e-6);
    assert!((board.face(1) - board.plane(1) - 0.06).abs() < 1e-6);
    assert!(board.centre - board.clear()[0] >= board.swept() + 0.03);
    tx.send(Command::Spray(true)).unwrap();
    run(&mut c, 0.05);
    assert_eq!(spraying(&c).as_deref(), Some("object 1  ·  to rest"));
    assert!(said(&c, "Spraying, 12 strokes across the front: the front 12 across and 6 up and down, the left side 2 up and down, the back 12 across and 6 up and down, the right side 2 up and down. The object is turned a quarter of the way round between faces, and the arm stands clear and waits while it turns; when the object is done the arm rests while the conveyor brings the next. A quarter turn is given 3 s and the conveyor 10 s, until it is switched off. Space stops it dead."));
    assert!(said(
        &c,
        "Spray: the object is 9.0 cm wide, 18.0 cm tall and 1.2 cm thick, hung with its middle "
    ));
    // Nothing in the whole loop asks the tool for more than its pace, or a joint for more speed
    // than it is allowed or to change speed harder than it should.
    let ((pace, share, hardest), (evenly, at_the_ends)) = match &c.program {
        Program::Spray(spray) => spray.asked_and_evenness(),
        _ => unreachable!(),
    };
    println!("the plans ask the tool for {:.3} m/s at most, a joint for {:.0} % of its speed and {hardest:.0} °/s² at most; over the middle half of a stroke at the front the tool never goes slower than {:.0} % of its pace, and at the ends of one it is down to {:.0} %", pace, share * 100.0, evenly * 100.0, at_the_ends * 100.0);
    assert!(
        pace <= 0.25 * 1.02 && pace >= 0.2 && share <= 1.05 && hardest <= 500.0 * 1.4,
        "{pace} {share} {hardest}"
    );
    // Over the middle of the work it keeps its pace. It turns round within the face it is
    // painting, so towards each end of a stroke it loses speed for the turn, gradually, and
    // picks it up again after it.
    assert!(
        evenly >= 0.7 && at_the_ends >= 0.2,
        "{evenly} {at_the_ends}"
    );
    let first = run_leg(&mut c, &g, &board);
    assert!(
        first.name.ends_with("to rest") && at_rest(&mut c, &rest),
        "it starts from rest"
    );

    let mut loops: Vec<Vec<Ran>> = Vec::new();
    for round in 1..=3 {
        let mut legs: Vec<Ran> = Vec::new();
        loop {
            let leg = run_leg(&mut c, &g, &board);
            let last = leg.name.ends_with("the next object comes in");
            assert!(
                leg.name.starts_with(&format!("object {round}  ·  ")),
                "{}",
                leg.name
            );
            if leg.name.ends_with("back to rest") {
                assert!(at_rest(&mut c, &rest), "loop {round} ends at rest");
            }
            legs.push(leg);
            if last {
                break;
            }
        }
        assert!(
            at_rest(&mut c, &rest),
            "it is still at rest when the next object has come"
        );
        loops.push(legs);
    }
    // The order of a loop: the front, the left side, the back, the right side, each straight in
    // front of the arm, with the object turned a quarter of the way round after each. At the
    // front and the back: getting there, the gripper opening, twelve strokes across with a turn
    // down a row between them, then six up and down (as far apart as the twelve across are)
    // with a turn along between them, the gripper shutting. At a side, which is 1.2 cm wide:
    // no strokes across at all, and two up and down. After each face the arm stands clear, and waits while the object turns.
    let names: Vec<String> = loops[0]
        .iter()
        .map(|l| l.name.trim_start_matches("object 1  ·  ").to_string())
        .collect();
    let places = super::spray::STATION_NAMES;
    let mut expected: Vec<String> = Vec::new();
    for (index, place) in places.into_iter().enumerate() {
        expected.push(format!("{place}  ·  getting there"));
        expected.push(format!("{place}  ·  opening the gripper"));
        let upright = if index % 2 == 0 {
            for n in 1..=12 {
                expected.push(format!("{place}  ·  across {n} of 12"));
                if n < 12 {
                    expected.push(format!("{place}  ·  down a row"));
                }
            }
            6
        } else {
            2
        };
        for n in 1..=upright {
            expected.push(format!("{place}  ·  up and down {n} of {upright}"));
            if n < upright {
                expected.push(format!("{place}  ·  along"));
            }
        }
        expected.push(format!("{place}  ·  closing the gripper"));
        expected.push("standing clear of the object".into());
        expected.push(format!(
            "the object is turning  ·  its {} comes round",
            places[(index + 1) % 4]
        ));
    }
    // Back at rest, it waits there while the conveyor carries that object out and the next in.
    expected.push("back to rest".into());
    expected.push("the conveyor is moving  ·  the next object comes in".into());
    assert_eq!(names, expected);

    let of = |place: &str, what: &str| -> Vec<&Ran> {
        loops[0]
            .iter()
            .filter(|l| l.name.contains(&format!("  ·  {place}  ·  {what}")))
            .collect()
    };
    // How far off its plane the tool ever was, how far from the tip it should have, how far behind.
    let (mut astray, mut leaning, mut behind) = (0.0f32, 0.0f32, 0.0f32);
    for (face, place) in places.into_iter().enumerate() {
        let sheet = super::spray::Sheet {
            plane: board.plane(face),
            across: board.across(face),
        };
        let wide = face % 2 == 0;
        // The tool never leaves the face: a stroke across stops short of each edge by the
        // depth of its turn (nine tenths of what the strokes are apart, here 1.2 cm), and the
        // strokes up and down are as far in from the edges.
        let short = 0.9 * tall / 11.0;
        let (lo, hi) = (short, sheet.across - short);
        let over_the_face = |leg: &Ran| {
            leg.least[1] >= -sheet.across / 2.0 - 0.004
                && leg.most[1] <= sheet.across / 2.0 + 0.004
                && leg.least[2] >= board.bottom() - 0.004
                && leg.most[2] <= board.top() + 0.004
        };
        // Across: straight across the face at its row's height, from one end to the other.
        let across = of(place, "across");
        assert_eq!(across.len(), if wide { 12 } else { 0 });
        for (n, leg) in across.iter().enumerate() {
            let row = high - tall * n as f32 / 11.0;
            let off = leg
                .off_circle
                .max((leg.most[2] - row).abs())
                .max((leg.least[2] - row).abs());
            astray = astray.max(off);
            assert!(
                off <= 0.006,
                "{}: flat in front of the face at its row: {:.1} mm off",
                leg.name,
                off * 1000.0
            );
            // From the top-left: the odd strokes go to the right, the even ones back to the left.
            let edge = sheet.point((if n % 2 == 0 { hi } else { lo }, row));
            assert!(
                (leg.tool[0] - edge[0]).hypot(leg.tool[1] - edge[1]) <= 0.01,
                "{}: from end to end: ends at {:?}, for {edge:?}",
                leg.name,
                leg.tool
            );
            assert!(over_the_face(leg), "{}: over the face", leg.name);
        }
        // Down a row: on towards the edge of the face and back, in the same plane, a row lower
        // at the end of it: up to the edge, and not beyond it.
        for leg in of(place, "down a row") {
            let s = leg.strayed();
            astray = astray.max(leg.off_circle);
            assert!(
                leg.off_circle <= 0.006 && (s[2] - tall / 11.0).abs() <= 0.006 && s[1] <= 0.02,
                "{}: round and down a row: {s:?}, {:.1} mm off the plane",
                leg.name,
                leg.off_circle * 1000.0
            );
            assert!(
                over_the_face(leg),
                "{}: the turn is over the face too: {:.1} to {:.1} mm across",
                leg.name,
                leg.least[1] * 1000.0,
                leg.most[1] * 1000.0
            );
        }
        // Up and down: a straight upright line the whole height, the base standing still, one
        // column after another. On a wide face from the side where the strokes across ended
        // to the other, the first one upwards; on a narrow one set in from its edges, the
        // first one downwards.
        let up_down = of(place, "up and down");
        assert_eq!(up_down.len(), if wide { 6 } else { 2 });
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
            let end = if (n % 2 == 0) == wide { high } else { low };
            assert!(
                (leg.tool[2] - end).abs() <= 0.006 && (s[2] - tall).abs() <= 0.012,
                "{}: the whole height: ends {:.1} cm up, having gone {:.1} cm",
                leg.name,
                leg.tool[2] * 100.0,
                s[2] * 100.0
            );
            let u = if wide {
                lo + (hi - lo) * n as f32 / 5.0
            } else {
                sheet.across * (n as f32 + 0.5) / 2.0
            };
            let column = sheet.point((u, end));
            assert!(
                (leg.tool[0] - column[0]).hypot(leg.tool[1] - column[1]) <= 0.006,
                "{}: in its column: at {:?} for {column:?}",
                leg.name,
                leg.tool
            );
            // No paint is sprayed past a face: every stroke up or down is over it.
            assert!(
                leg.least[1] >= -sheet.across / 2.0 - 0.004
                    && leg.most[1] <= sheet.across / 2.0 + 0.004,
                "{}: over the face, not beside it: {:.1} to {:.1} mm",
                leg.name,
                leg.least[1] * 1000.0,
                leg.most[1] * 1000.0
            );
        }
        // Along: a turn beyond the end of the stroke and back, to the next column, within the
        // height of the object.
        for leg in of(place, "along") {
            astray = astray.max(leg.off_circle);
            assert!(
                leg.off_circle <= 0.006
                    && leg.strayed()[2] <= 0.021
                    && leg.least[2] >= board.bottom() - 0.004
                    && leg.most[2] <= board.top() + 0.004,
                "{}: round and along: {:.1} mm off the plane, {:.1} mm up or down",
                leg.name,
                leg.off_circle * 1000.0,
                leg.strayed()[2] * 1000.0
            );
        }
        for leg in loops[0].iter().filter(|l| {
            l.name.contains(&format!("  ·  {place}")) && !l.name.contains("getting there")
        }) {
            leaning = leaning.max(leg.tilt);
            behind = behind.max(leg.behind);
        }
    }
    // The hand: at every face the gripper is shut on the way there, opens before the first
    // stroke, stays open through every stroke and every turn, and shuts after the last; and the
    // roll is as it rests at the front and at the back, and at its chosen angle at either side.
    for (index, place) in places.into_iter().enumerate() {
        let near = |at: f32, wanted: i32| (at - wanted as f32).abs() <= 15.0;
        for leg in loops[0]
            .iter()
            .filter(|l| l.name.contains(&format!("  ·  {place}  ·  ")))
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
    // Every face is painted straight in front of the arm: none of them is out to a side. The
    // sides, with the object turned edge on, are painted from nearer than the front and the back.
    let where_ = |place: &str| -> (f32, f32) {
        let legs = of(place, "up and down");
        let n = legs.len() as f32;
        (
            legs.iter().map(|l| l.tool[0]).sum::<f32>() / n,
            legs.iter().map(|l| l.tool[1]).sum::<f32>() / n,
        )
    };
    let spots: Vec<(f32, f32)> = places.iter().map(|place| where_(place)).collect();
    for (face, spot) in spots.iter().enumerate() {
        assert!(
            spot.1.abs() < 0.01 && (spot.0 - board.plane(face)).abs() < 0.006,
            "the {} is painted straight in front: {spot:?}",
            places[face]
        );
    }
    assert!(
        (spots[0].0 - spots[1].0 - (board.wide - board.thick) / 2.0).abs() < 0.006
            && (spots[2].0 - spots[0].0).abs() < 0.004
            && (spots[3].0 - spots[1].0).abs() < 0.004,
        "{spots:?}"
    );
    // After every face the arm stands clear of the object, and while the object turns it does
    // not move at all: it waits the three seconds the turn is given.
    let clear = board.clear();
    let stands: Vec<&Ran> = loops[0]
        .iter()
        .filter(|l| l.name.contains("standing clear"))
        .collect();
    let waits: Vec<&Ran> = loops[0]
        .iter()
        .filter(|l| l.name.contains("the object is turning"))
        .collect();
    assert_eq!((stands.len(), waits.len()), (4, 4));
    for leg in &stands {
        let off = (0..3)
            .map(|k| (leg.tool[k] - clear[k]).powi(2))
            .sum::<f32>()
            .sqrt();
        assert!(
            off <= 0.008,
            "{}: at {:?}, for {clear:?}",
            leg.name,
            leg.tool
        );
        assert!(
            (leg.end[4] - turned[0] as f32).abs() <= 15.0
                && (leg.end[5] - shut as f32).abs() <= 15.0,
            "{}: the hand as it rests, the gripper shut",
            leg.name
        );
    }
    // And when the object is done it does not move either while the conveyor carries it out
    // and brings the next: ten seconds, at rest.
    let line: Vec<&Ran> = loops[0]
        .iter()
        .filter(|l| l.name.contains("the conveyor is moving"))
        .collect();
    assert_eq!(line.len(), 1);
    assert!(
        deg(line[0].moved.iter().copied().fold(0.0f32, f32::max)) <= 0.5
            && (line[0].seconds - 10.0).abs() <= 0.05,
        "the arm rests while the conveyor moves: {:.2} s",
        line[0].seconds
    );
    for leg in &waits {
        let most = leg.moved.iter().copied().fold(0.0f32, f32::max);
        assert!(
            deg(most) <= 0.5,
            "{}: the arm does not move while the object turns: {:.2}°",
            leg.name,
            deg(most)
        );
        assert!(
            (leg.seconds - 3.0).abs() <= 0.05,
            "{}: it waits as long as the turn is given: {:.2} s",
            leg.name,
            leg.seconds
        );
    }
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
            if std::env::var("WHERE").is_ok() {
                let off: Vec<f32> = (0..6).map(|j| deg(a.end[j] - b.end[j])).collect();
                if off.iter().any(|o| o.abs() > 0.5) || (a.seconds - b.seconds).abs() > 0.03 {
                    println!(
                        "  {}: {:.2} s then {:.2} s; ends differ by {off:.2?}",
                        a.name, a.seconds, b.seconds
                    );
                }
            }
        }
    }
    if std::env::var("WHERE").is_ok() {
        let mut later = 0.0f32;
        for (a, b) in loops[1].iter().zip(loops[2].iter()) {
            for j in 0..6 {
                later = later.max(deg((a.end[j] - b.end[j]).abs()));
            }
        }
        println!("  between the second loop and the third: {later:.2}°");
        println!(
            "  keeps {:?} fell at {:?}\n  bias {:.1?}",
            c.spray_keeps, c.spray_fell_at, c.spray_bias
        );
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
    let per_face: Vec<f32> = places
        .iter()
        .map(|place| {
            loops[0]
                .iter()
                .filter(|l| l.name.contains(&format!("  ·  {place}")))
                .map(|l| l.seconds)
                .sum()
        })
        .collect();
    println!("{} pieces a loop; loops take {laps:.2?} s (the faces {per_face:.1?} s); a stroke across takes {stroke:.2} s, the turn after it {turn:.2} s, the slowest up or down {upright:.2} s; worst difference between loops: {worst_place:.2}° in place, {worst_time:.2} s in a piece; the tool is never more than {:.1} mm off its plane, {leaning:.1}° from the tip it should have, a joint never more than {behind:.1}° behind; swings {swing:.0?}", loops[0].len(), astray * 1000.0);
    // No paint wasted on the sides: a side takes a small part of the time the front does.
    assert!(
        per_face[1] < per_face[0] * 0.45 && per_face[3] < per_face[2] * 0.45,
        "{per_face:?}"
    );
    assert!(
        leaning <= 2.5,
        "the tool keeps the tip it should have at every height: {leaning:.1}°"
    );
    assert!(
        behind <= 5.0,
        "the joints keep up with their strokes: {behind:.1}° behind at the worst"
    );
    assert!(
        swing[0] >= 9.0 && swing[1] >= 30.0 && swing[2] >= 30.0 && swing[3] >= 30.0,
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
    let board = board_of(&c);
    let (low, high) = (board.low, board.high);
    spray_briefly(&tx, 4, 1);
    run(&mut c, 0.05);
    // Part of the way along the third stroke across at the front, the shoulder lets go.
    spray_until(&mut c, "front  ·  across 3 of 4");
    run(&mut c, 0.08);
    let (_, y_then, _, _) = tool_at(&c, &g);
    sim(&mut c).write(2, REG_TORQUE_ENABLE, &[0]).unwrap();
    let seen = spray_until(&mut c, "waiting for shoulder_lift");
    assert!(seen.len() <= 3, "{seen:?}");
    // (A stroke across the object is a quarter of a second's work at this pace: by the time
    // the joint is seen to have let go the tool may be in the turn after it, which belongs to
    // the same pass.)
    assert!(
        said(&c, "shoulder_lift let go while spraying (front  ·  across 3 of 4). The spray stays on: it waits for it, then takes up again where that pass began.")
            || said(&c, "shoulder_lift let go while spraying (front  ·  down a row). The spray stays on: it waits for it, then takes up again where that pass began.")
    );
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
        "front  ·  up and down 2 of 2",
        "standing clear of the object",
        "the object is turning  ·  its left side comes round",
        "left side  ·  up and down 1 of 2",
        "back  ·  across 1 of 4",
        "right side  ·  up and down 2 of 2",
        "right side  ·  closing the gripper",
        "the object is turning  ·  its front comes round",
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
    assert!(said(&c2, "Spray done: one object. The arm is at rest."));
    assert!(at_rest(&mut c2, &rest));

    // A servo that stops answering altogether is waited for in the same way.
    let (mut c, tx, _rest) = ready_to_dance();
    spray_briefly(&tx, 4, 0);
    run(&mut c, 0.05);
    spray_until(&mut c, "back  ·  up and down 2 of 2");
    run(&mut c, 0.3);
    sim(&mut c).servo(3).id = 99;
    spray_until(&mut c, "waiting for elbow_flex");
    run(&mut c, 5.0);
    assert!(
        spraying(&c).unwrap().contains("waiting for elbow_flex"),
        "it waits as long as it takes"
    );
    sim(&mut c).servo(99).id = 3;
    let seen = spray_until(&mut c, "standing clear of the object");
    assert!(
        seen.iter()
            .any(|n| n == "object 1  ·  back  ·  going back to up and down 2 of 2")
            && seen
                .iter()
                .filter(|n| *n == "object 1  ·  back  ·  up and down 2 of 2")
                .count()
                == 1,
        "{seen:?}"
    );
    // And one that lets go while the arm is standing clear, waiting for the object to turn:
    // the spray waits for it, and then the wait for the turn is simply begun again.
    spray_until(
        &mut c,
        "the object is turning  ·  its right side comes round",
    );
    run(&mut c, 1.0);
    sim(&mut c).write(2, REG_TORQUE_ENABLE, &[0]).unwrap();
    spray_until(&mut c, "waiting for shoulder_lift");
    let seen = spray_until(&mut c, "right side  ·  getting there");
    assert!(
        !seen.iter().any(|n| n.contains("going back")),
        "there is no pass to go back to: {seen:?}"
    );
}

#[test]
fn a_spray_that_loses_the_board_takes_up_again_at_the_pass_it_was_on_when_the_board_is_back() {
    let (mut c, tx, rest) = ready_to_dance();
    spray_briefly(&tx, 4, 1);
    run(&mut c, 0.05);
    spray_until(&mut c, "back  ·  across 2 of 4");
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
            doing.contains("back  ·  ") && doing.ends_with("waiting for the board"),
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
    assert_eq!(seen[from + 1], "back  ·  opening the gripper");
    assert_eq!(seen[from + 2], "back  ·  across 2 of 4");
    assert!(seen
        .iter()
        .any(|n| n == "right side  ·  up and down 2 of 2"));
    assert!(said(&c, "Spray done: one object. The arm is at rest."));
    assert!(at_rest(&mut c, &rest));

    // Switched off while the board is away, it goes to rest when the board is back.
    let (mut c, tx, rest) = ready_to_dance();
    spray_briefly(&tx, 4, 0);
    run(&mut c, 0.05);
    spray_until(&mut c, "front  ·  up and down 1 of 2");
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
fn the_object_is_hung_where_this_arm_can_paint_all_four_of_its_faces() {
    use super::spray::{angles_at, layout, lean_at, Board};
    let (mut c, _tx, _rest) = ready_to_dance();
    let (g, notes) = c.spray_geometry().unwrap();
    assert!(notes.is_empty(), "{notes:?}");
    // The base faces the object half way between the two angles kept for it (−35.5° and 40°,
    // as its card shows them, for an arm set up before the object was the one to turn).
    let base = c.config.find(1).unwrap().clone();
    assert!(
        (base.degrees_of(g.base.at.round() as i32) - 2.25).abs() < 0.2,
        "it faces the object at {:.1}°",
        base.degrees_of(g.base.at.round() as i32),
    );
    // Angles beyond the base's travel are taken as far as its travel goes, and that is said.
    c.config.spray.pan_from = -170.0;
    c.config.spray.pan_to = 40.0;
    let (clipped, notes) = c.spray_geometry().unwrap();
    assert!(
        notes.iter().any(|n| n.contains(
            "The base cannot turn to where it is set to face the object (-170.0° to 40.0°)"
        )),
        "{notes:?}"
    );
    assert!(clipped.base.at >= clipped.base.room.0);
    c.config.spray.pan_from = -35.5;
    c.config.spray.pan_to = 40.0;
    // Everywhere the tool has to go over every face, at every height (it never goes beyond
    // the edges of a face), is a place the arm has room for: nowhere is a joint asked beyond
    // its travel.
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
    let all_over = |g: &super::spray::Geometry, b: &Board, spare: f32| -> bool {
        (0..4).all(|face| {
            let half = b.across(face) / 2.0;
            (0..=20).all(|i| {
                let y = -half + 2.0 * half * i as f32 / 20.0;
                (0..=20).all(|k| {
                    let z =
                        b.bottom() - spare + (b.top() - b.bottom() + 2.0 * spare) * k as f32 / 20.0;
                    reached(g, [b.plane(face), y, z])
                })
            })
        })
    };
    let laid = layout(&g, &c.config.spray).unwrap();
    let board = laid.board;
    println!("a board 9 × 18 × 1.2 cm hangs {:.1} cm out, from {:.1} to {:.1} cm up; the tool {:.1} cm out before its front, {:.1} before its sides", board.centre * 100.0, board.bottom() * 100.0, board.top() * 100.0, board.plane(0) * 100.0, board.plane(1) * 100.0);
    assert!(
        laid.notes.is_empty() && all_over(&g, &board, 0.0),
        "{board:?}"
    );
    assert!(board.bottom() >= 0.079 && board.top() <= 0.291, "{board:?}");
    assert!(
        reached(&g, board.clear()),
        "and where it waits while the object turns"
    );
    // The faces are the object's: the front and the back as wide as it is, the sides as wide as
    // it is thick; and the sides, being nearer the arm with the object edge on, are painted
    // from nearer.
    assert!(
        board.across(0) == 0.09
            && board.across(2) == 0.09
            && board.across(1) == 0.012
            && board.across(3) == 0.012
    );
    assert!(
        (board.plane(0) - board.plane(1) - 0.039).abs() < 1e-5 && board.plane(2) == board.plane(0)
    );
    // A wide face is painted both ways; a narrow one only up and down. The strokes up and
    // down are as far apart as the strokes across (here 15 cm of height in eleven steps:
    // 1.36 cm), over the width the tool keeps to: so the paint goes on as thick one way as the
    // other, and no stroke is laid where it would be sprayed past the object.
    use super::spray::columns_for;
    let apart = 0.15 / 11.0;
    assert_eq!(
        (
            columns_for(0.06, apart, 12, false),
            columns_for(0.012, apart, 12, true),
            columns_for(0.03, apart, 12, false),
            columns_for(0.13, apart, 12, false),
            columns_for(0.30, apart, 12, false),
        ),
        (5, 2, 3, 11, 16)
    );
    assert_eq!(
        (
            columns_for(0.06, 0.15, 1, false),
            columns_for(0.012, 0.15, 1, true)
        ),
        (0, 1),
        "one stroke each way: one across a wide face, one down a narrow one"
    );
    for (face, place) in laid.places.iter().enumerate() {
        let across = place
            .rows
            .iter()
            .filter(|p| p.1.starts_with("across"))
            .count();
        let upright = place
            .columns
            .iter()
            .filter(|p| p.1.starts_with("up"))
            .count();
        assert_eq!(
            (across, upright),
            if face % 2 == 0 { (12, 6) } else { (0, 2) },
            "face {face}"
        );
    }
    // An object taller than the arm can paint at that distance is painted over the middle of
    // its height, and that is said.
    c.config.spray.tall_cm = 21.0;
    c.config.spray.wide_cm = 16.0;
    c.config.spray.thick_cm = 8.0;
    let big = layout(&g, &c.config.spray).unwrap();
    println!(
        "a board 16 × 21 × 8 cm hangs {:.1} cm out and is painted from {:.1} to {:.1} cm up: {:?}",
        big.board.centre * 100.0,
        big.board.bottom() * 100.0,
        big.board.top() * 100.0,
        big.notes
    );
    assert!(all_over(&g, &big.board, 0.0), "{:?}", big.board);
    assert!(
        big.board.centre > board.centre + 0.02,
        "a wider object hangs further out, to keep the tool off its sides"
    );
    let painted = big.board.top() - big.board.bottom();
    assert!(
        painted <= 0.2101
            && (painted >= 0.2099
                || big.notes.iter().any(|n| n.contains(
                    "The object is set 21 cm tall, and at that width this arm can paint"
                ))),
        "{painted} {:?}",
        big.notes
    );
    // Its sides are 8 cm wide: they are painted both ways too, with fewer strokes up and down.
    let side = &big.places[1];
    assert!(
        side.rows
            .iter()
            .filter(|p| p.1.starts_with("across"))
            .count()
            == 12
            && side
                .columns
                .iter()
                .filter(|p| p.1.starts_with("up"))
                .count()
                == 4
    );
    c.config.spray.tall_cm = 18.0;
    c.config.spray.wide_cm = 9.0;
    c.config.spray.thick_cm = 1.2;

    // An arm whose shoulder has less travel paints less of its height, and still reaches all of
    // what it paints.
    let mut short = g;
    short.shoulder.room.1 = short.shoulder.at + counts(100.0);
    let less = layout(&short, &c.config.spray).unwrap();
    assert!(
        less.board.top() - less.board.bottom() < 0.179
            && all_over(&short, &less.board, 0.0)
            && less
                .notes
                .iter()
                .any(|n| n.contains("it paints the middle")),
        "{:?} against {board:?}: {:?}",
        less.board,
        less.notes
    );
    // And an arm that can hardly reach forwards at all says the object is beyond it.
    let mut none = g;
    none.elbow.room = (none.elbow.at - 20.0, none.elbow.at + 20.0);
    let why = layout(&none, &c.config.spray).err().map(|e| e.to_string());
    assert!(
        why.as_deref().is_some_and(
            |w| w.starts_with("This arm cannot reach an object 9 cm wide and 1.2 cm thick")
        ),
        "{why:?}"
    );

    // The settings are kept within what can be hung in front of this arm at all.
    c.handle(Command::SprayObject {
        wide_cm: 90.0,
        tall_cm: 1.0,
        thick_cm: f32::NAN,
        turn_s: 0.0,
        turn_by_hand: false,
        turn_clockwise: false,
        line_s: 10.0,
    })
    .unwrap();
    let area = &c.config.spray;
    assert_eq!(
        (
            area.wide_cm,
            area.tall_cm,
            area.thick_cm,
            area.turn_s,
            area.turn_clockwise
        ),
        (16.0, 6.0, 0.5, 1.0, false)
    );
}

#[test]
fn the_panel_as_it_comes_is_tall_and_slim_and_the_arm_paints_all_of_it() {
    use super::spray::layout;
    // As it comes the object is a panel wide enough to sweep across: 12 cm wide, 21 tall,
    // 1.2 thick, with eight strokes each way. (It was 5 cm wide, and the strokes across it
    // were over in a fraction of a second each.)
    let fresh = crate::arm::SprayConfig::default();
    assert_eq!(
        (fresh.wide_cm, fresh.tall_cm, fresh.thick_cm, fresh.strokes),
        (12.0, 21.0, 1.2, 8)
    );
    let (mut c, tx, rest) = ready_to_dance();
    c.config.spray = fresh;
    let (g, _) = c.spray_geometry().unwrap();
    // That is as tall as this arm paints anything, and it paints all of it: from 8 cm above
    // its foot to 29.
    let laid = layout(&g, &c.config.spray).unwrap();
    let board = laid.board;
    assert!(laid.notes.is_empty(), "{:?}", laid.notes);
    assert!(
        (board.top() - board.bottom() - 0.21).abs() < 1e-4
            && board.bottom() >= 0.079
            && board.top() <= 0.291,
        "{board:?}"
    );
    // Twelve strokes across its front and its back and three up and down, as far apart; on
    // its edges, 1.2 cm wide, none across and two up and down.
    for (face, place) in laid.places.iter().enumerate() {
        let across = place
            .rows
            .iter()
            .filter(|p| p.1.starts_with("across"))
            .count();
        let upright = place
            .columns
            .iter()
            .filter(|p| p.1.starts_with("up"))
            .count();
        if face % 2 == 0 {
            assert!(
                across == 8 && (4..=6).contains(&upright),
                "face {face}: {across}, {upright}"
            );
        } else {
            assert!(
                across == 0 && (1..=2).contains(&upright),
                "face {face}: {across}, {upright}"
            );
        }
    }
    // A whole loop of it, at the usual pace: every stroke on its path, the joints keeping up,
    // rest at the end.
    tx.send(Command::SpraySettings {
        strokes: 8,
        speed: 1,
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
    assert!(said(
        &c,
        "Spray: the object is 12.0 cm wide, 21.0 cm tall and 1.2 cm thick, hung with its middle "
    ));
    let (mut astray, mut behind, mut lap) = (0.0f32, 0.0f32, 0.0f32);
    while spraying(&c).is_some() {
        let leg = run_leg(&mut c, &g, &board);
        let s = leg.strayed();
        lap += leg.seconds;
        astray = astray.max(leg.off_circle);
        if leg.name.contains("across") {
            astray = astray.max(s[2]);
        }
        if leg.name.contains("up and down") {
            astray = astray.max(s[0]).max(s[1]);
        }
        behind = behind.max(leg.behind);
    }
    println!("the panel as it comes hangs {:.1} cm out, {:.1} to {:.1} cm up: a loop of {lap:.1} s, never more than {:.1} mm off its path, {behind:.1}° behind", board.centre * 100.0, board.bottom() * 100.0, board.top() * 100.0, astray * 1000.0);
    assert!(astray <= 0.006, "{:.1} mm off its path", astray * 1000.0);
    assert!(behind < 8.0, "{behind:.1}° behind");
    assert!(!said(&c, "cannot get to its place") && at_rest(&mut c, &rest));
}

#[test]
fn slow_or_fast_small_or_big_the_strokes_keep_to_their_paths() {
    // (strokes, speed, the object in centimetres): the slowest over the usual board, and the
    // fastest over a small one and over a big one with sides wide enough to paint both ways.
    for (strokes, speed, (wide_cm, tall_cm, thick_cm)) in [
        (3usize, 0usize, (9.0f32, 18.0f32, 1.2f32)),
        (4, 2, (4.0, 8.0, 0.6)),
        (3, 2, (14.0, 20.0, 5.0)),
    ] {
        let (mut c, tx, rest) = ready_to_dance();
        let (g, _) = c.spray_geometry().unwrap();
        c.handle(Command::SprayObject {
            wide_cm,
            tall_cm,
            thick_cm,
            turn_s: 1.0,
            turn_by_hand: false,
            turn_clockwise: true,
            line_s: 10.0,
        })
        .unwrap();
        let board = board_of(&c);
        tx.send(Command::SpraySettings {
            strokes,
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
            let leg = run_leg(&mut c, &g, &board);
            let s = leg.strayed();
            lap += leg.seconds;
            // In the plane before its face all the way; a stroke across at one height, and a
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
        println!("{strokes} strokes, speed {speed}, {wide_cm} × {tall_cm} × {thick_cm} cm: a loop of {lap:.1} s, a stroke across in {quickest:.2} s, never more than {:.1} mm off its path, {behind:.1}° behind", astray * 1000.0);
        assert!(
            astray <= 0.006,
            "{wide_cm} cm wide, speed {speed}: {:.1} mm off its path",
            astray * 1000.0
        );
        // (A joint is told where to be a little ahead of time, by as long as it runs late, so
        // its setpoint leads it at speed. It is never so far ahead that it has to be held back.)
        assert!(
            behind < 8.0,
            "{wide_cm} cm wide, speed {speed}: {behind:.1}° behind"
        );
        assert!(at_rest(&mut c, &rest));
    }
}

#[test]
fn a_spray_of_so_many_loops_stops_by_itself_at_rest() {
    let (mut c, tx, rest) = ready_to_dance();
    tx.send(Command::SpraySettings {
        strokes: 2,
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
    assert_eq!(spraying(&c).as_deref(), Some("object 1  ·  to rest"));
    c.publish();
    assert!(c.shared.lock().unwrap().spraying.is_some());
    let mut t = 0.0;
    let mut second = false;
    while let Some(doing) = spraying(&c) {
        assert!(t < 300.0);
        second |= doing.starts_with("object 2");
        run(&mut c, 0.05);
        t += 0.05;
    }
    assert!(second, "there was a second loop");
    assert!(said(
        &c,
        "A quarter turn is given 3 s and the conveyor 10 s, 2 objects. Space stops it dead."
    ));
    assert!(said(&c, "Spray done: 2 objects. The arm is at rest."));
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
    // A face is painted from its top-left corner: on an arm whose base counts up to the right,
    // that is towards lower readings.
    let side_first_visited = |swap: bool| -> f32 {
        let (mut c, tx, _rest) = ready_to_dance();
        tx.send(Command::SpraySettings {
            strokes: 2,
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
                .contains("front  ·  across 1 of 2")
            {
                return pos(&c, 1) as f32 - facing;
            }
        }
    };
    let (usual, swapped) = (side_first_visited(false), side_first_visited(true));
    assert!(
        usual < -40.0 && swapped > 40.0,
        "the switch turns it round: {usual:.0} and {swapped:.0} counts from straight ahead"
    );

    // The shoulder and the elbow are read off the rest pose, and the other switch turns that round.
    let (mut c, tx, _rest) = ready_to_dance();
    let (g, _) = c.spray_geometry().unwrap();
    tx.send(Command::SpraySettings {
        strokes: 8,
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
            && (shows(roll, turned[3]) + 65.5).abs() < 0.2
            && (shows(grip, open) - 20.0).abs() < 0.2,
        "{turned:?} {open}"
    );
    // At the front and at the back the roll is as it rests, and shut is where the gripper rests.
    let rests = |id: u8| c.rest_targets().iter().find(|t| t.0 == id).unwrap().1;
    assert!(turned[0] == rests(roll) && turned[2] == rests(roll) && shut == rests(grip));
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
    assert!(said(&c, "Spray done: one object. The arm is at rest."));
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
    // It is laid out for the arm as the spray takes it to be: the object where the spray hangs
    // it, its four faces, two roads over each. On the front and the back the road across is
    // four strokes with the three turns between them, end to end; a side has no road across
    // it; and every road up and down here is two strokes and the turn between them.
    let (g, _) = c.spray_geometry().unwrap();
    assert_eq!(pic.geometry, g);
    assert_eq!(pic.board, board_of(&c));
    assert_eq!(pic.places.len(), 4);
    for (face, place) in pic.places.iter().enumerate() {
        assert_eq!(
            (place.sheet.across, place.sheet.plane),
            (pic.board.across(face), pic.board.plane(face))
        );
        for (which, road) in place.roads.iter().enumerate() {
            let strokes = match (face % 2 == 0, which) {
                (true, 0) => 4,
                (false, 0) => 0,
                (_, _) => 2,
            };
            assert_eq!(
                road.stretches.len(),
                (2 * strokes as usize).saturating_sub(1)
            );
            assert_eq!(road.stretches.iter().filter(|s| s.stroke).count(), strokes);
            if strokes == 0 {
                assert_eq!(road.length, 0.0);
                continue;
            }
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
            waiting: false,
            facing: 0.0,
            turning: false,
            wants_turn: false,
            moving: false,
            moved: 0.0,
            off: None,
            by_hand: false,
            paint: false,
            hand: None,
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
    // Then the object turns, and the picture is told how far round it is: the arm standing
    // clear with the front still towards it; a quarter of the way round, steadily, while the
    // arm waits; and the left side towards the arm when it sets out again.
    spray_until(&mut c, "standing clear of the object");
    let at = spray_now(&c).unwrap();
    assert!(at.place.is_none() && at.facing == 0.0 && !at.turning && at.along.is_none());
    spray_until(&mut c, "the object is turning");
    let (mut was, mut seconds) = (0.0f32, 0.0f32);
    while spraying(&c).is_some_and(|doing| doing.starts_with("the object is turning")) {
        let at = spray_now(&c).unwrap();
        assert!(
            at.turning && !at.wants_turn && at.place.is_none() && at.facing >= was,
            "{at:?}"
        );
        assert!(
            (at.facing - seconds / 3.0).abs() < 0.02,
            "{} after {seconds} s",
            at.facing
        );
        was = at.facing;
        run(&mut c, TICK_S);
        seconds += TICK_S;
    }
    assert!(
        was > 0.98 && (seconds - 3.0).abs() < 0.05,
        "{was} {seconds}"
    );
    let at = spray_now(&c).unwrap();
    assert!(
        at.facing == 1.0 && !at.turning && at.place == Some(1),
        "{at:?}"
    );
    // And so on round: the back, the right side, and the front again by the time it rests.
    let mut faced = vec![1.0f32];
    while spraying(&c).is_some() {
        let at = spray_now(&c).unwrap();
        if !at.turning && faced.last() != Some(&at.facing) {
            faced.push(at.facing);
        }
        if let Some(place) = at.place {
            assert_eq!(
                at.facing, place as f32,
                "the face it paints is the one towards it"
            );
        }
        run(&mut c, TICK_S);
    }
    assert_eq!(faced, vec![1.0, 2.0, 3.0, 0.0]);
}

#[test]
fn the_picture_is_drawn_live_and_cheaply_and_says_why_when_there_is_nothing_to_draw() {
    use crate::scene::{Live, Scene};
    let (mut c, tx, _rest) = ready_to_dance();
    spray_briefly(&tx, 12, 1);
    run(&mut c, 0.05);
    spray_until(&mut c, "front  ·  across 3 of 12");
    run(&mut c, 0.15);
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
        cover: None,
        lidar: None,
    };
    let spraying_shapes = draw(&mut scene, &c.config, &live, 0.0);
    // It has kept up: two strokes across the front are painted, and some of the third.
    let road = &crate::controller::picture(&c.config).unwrap().places[0].roads[0];
    let painted = scene.painted(0, 0);
    assert!(
        painted > road.stretches[4].from && painted < road.stretches[4].to,
        "{painted}"
    );
    // What the arm did not paint is not painted in the picture: with the middle of the second
    // stroke left bare, that stroke is drawn in two pieces where it was one with its
    // neighbour.
    let second = &road.stretches[2];
    let third = (second.to - second.from) / 3.0;
    let whole = draw(&mut scene, &c.config, &live, 0.0);
    scene.leave_bare(0, 0, second.from + third, second.to - third);
    let holed = draw(&mut scene, &c.config, &live, 0.0);
    assert!(
        holed > whole,
        "{holed} shapes with a stretch left bare, {whole} without"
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
    // there is no cone, no mark and no patch, but the roads of all three places show. (So the
    // two counts sit close together rather than strictly ordered.)
    let quiet = draw(
        &mut scene,
        &c.config,
        &Live {
            position: &nothing,
            at: None,
            stamp: None,
            cover: None,
            lidar: None,
        },
        2.0,
    );
    assert!(
        quiet > 100 && quiet < spraying_shapes * 2,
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
            cover: None,
            lidar: None,
        },
        3.0,
    );
    // (The floor and the controls over the picture are drawn either way; the arm, the thing
    // and its roads are what is missing.)
    assert!(none > 0 && none < quiet - 60, "{none} and {quiet}");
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
    let mut sums = [(0.0f32, 0usize, 0.0f32, 0.0f32); 4];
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
        for ((mean, most, _), place) in
            places
                .iter()
                .zip(["front", "left side", "back", "right side"])
        {
            assert!(
                mean * 1000.0 <= mean_mm && most * 1000.0 <= most_mm,
                "{name}, at the {place}: {:.1} mm on the average, {:.1} at the most",
                mean * 1000.0,
                most * 1000.0
            );
        }
        // An arm that keeps up is not waited for at this pace: the loop takes as long as
        // planned. One set to Smooth pushes half as hard for the same distance from its goal
        // and so runs further behind: it is given less of the pace (see `KEEPS_`), and takes
        // longer, more so with weight on it.
        let planned = if build.p_gain == 32 {
            (seconds - 96.0).abs() < 3.0
        } else {
            (90.0..128.0).contains(&seconds)
        };
        assert!(planned, "{name}: a loop of {seconds:.1} s");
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
    for ((mean, most, _), place) in places
        .iter()
        .zip(["front", "left side", "back", "right side"])
    {
        assert!(
            mean * 1000.0 <= 8.5 && most * 1000.0 <= 34.0,
            "at the {place}: {:.1} mm on the average, {:.1} at the most",
            mean * 1000.0,
            most * 1000.0
        );
    }
    assert!(seconds > 70.0 && seconds < 118.0, "{seconds}");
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
                    .zip(["front", "left side", "back", "right side"])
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
    run(&mut c, 0.1);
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
    assert_eq!(
        seen.last().map(String::as_str),
        Some("the conveyor is moving  ·  the next object comes in")
    );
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
    // (Over the whole loop: the moves between faces, where goals do not glide, and the
    // waits, where nothing is sent at all, are the same either way.)
    assert!(smooth < rough * 0.65, "{smooth} against {rough}");
    // And the tool keeps to its mark as well as it did.
    for (a, b) in stepping.iter().zip(&gliding) {
        assert!(b.0 < a.0 + 0.0005 && b.1 < a.1 + 0.002, "{a:?} then {b:?}");
    }
    // A goal goes out with a speed only while its joint follows a stroke.
    let (mut c, tx, _rest) = ready_to_dance();
    // (Gliding comes switched off: here it is switched on.)
    c.config.spray.glide = true;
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
    // (Gliding comes switched off: here it is switched on.)
    c.config.spray.glide = true;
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
    assert_eq!(
        seen.last().map(String::as_str),
        Some("the conveyor is moving  ·  the next object comes in")
    );
    assert!(!said(&c, "cannot get to its place") && at_rest(&mut c, &rest));
    assert!(c.gliding.is_empty() && c.glide_refused);
    // Nor the next time the program is started: the switch has been turned off.
    assert!(!c.config.spray.glide);
    // Switched on again by hand, it is tried again.
    tx.send(Command::SprayGlide(true)).unwrap();
    run(&mut c, 0.05);
    assert!(!c.glide_refused && c.config.spray.glide && c.config.spray.glide_asked);
}

#[test]
fn stopped_again_and_again_at_any_moment_the_spray_still_does_its_whole_loop_once() {
    let (mut c, tx, rest) = ready_to_dance();
    spray_briefly(&tx, 3, 1);
    run(&mut c, 0.05);
    // Every stroke of the loop, in the order it is to be done.
    let mut due: Vec<String> = Vec::new();
    for (face, place) in ["front", "left side", "back", "right side"]
        .into_iter()
        .enumerate()
    {
        if face % 2 == 0 {
            for n in 1..=3 {
                due.push(format!("{place}  ·  across {n} of 3"));
            }
            for n in 1..=2 {
                due.push(format!("{place}  ·  up and down {n} of 2"));
            }
        } else {
            for n in 1..=2 {
                due.push(format!("{place}  ·  up and down {n} of 2"));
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

// -- the conveyor brings the next object, and the arm rests ----------------------------------

#[test]
fn when_an_object_is_done_the_arm_rests_while_the_conveyor_brings_the_next() {
    let (mut c, tx, rest) = ready_to_dance();
    c.handle(Command::SprayObject {
        wide_cm: 9.0,
        tall_cm: 18.0,
        thick_cm: 1.2,
        turn_s: 1.0,
        turn_by_hand: false,
        turn_clockwise: true,
        line_s: 6.0,
    })
    .unwrap();
    // Two objects.
    spray_briefly(&tx, 2, 2);
    run(&mut c, 0.05);
    assert!(said(
        &c,
        "A quarter turn is given 1 s and the conveyor 6 s, 2 objects. Space stops it dead."
    ));
    let at = spray_now(&c).unwrap();
    assert!(!at.moving && at.moved == 0.0, "{at:?}");
    // All through the first object nothing is carried anywhere.
    let moving = "the conveyor is moving  ·  the next object comes in";
    let mut seen: Vec<String> = Vec::new();
    while spraying(&c).is_some_and(|doing| !doing.contains(moving)) {
        let at = spray_now(&c).unwrap();
        assert!(!at.moving && at.moved == 0.0, "{at:?}");
        let doing = spraying(&c).unwrap();
        if seen.last() != Some(&doing) {
            seen.push(doing);
        }
        run(&mut c, TICK_S);
    }
    // The object was done, all four faces of it, and the arm went to rest before the conveyor
    // moved.
    assert_eq!(
        seen.last().map(String::as_str),
        Some("object 1  ·  back to rest")
    );
    assert!(seen
        .iter()
        .any(|n| n.contains("right side  ·  up and down 2 of 2")));
    // The conveyor moves: six seconds, steadily; the arm at rest all the while, at no face,
    // nothing turning.
    let (mut was, mut seconds) = (0.0f32, 0.0f32);
    while spraying(&c).as_deref() == Some(&format!("object 1  ·  {moving}")) {
        let at = spray_now(&c).unwrap();
        assert!(
            at.moving && !at.turning && !at.wants_turn && at.place.is_none() && at.coat == 1,
            "{at:?}"
        );
        assert!(
            at.moved >= was && (at.moved - seconds / 6.0).abs() < 0.02,
            "{at:?}"
        );
        assert!(at.facing == 0.0, "the next one comes front first");
        was = at.moved;
        if seconds > 0.3 {
            assert!(at_rest(&mut c, &rest), "it rests while the conveyor moves");
        }
        run(&mut c, TICK_S);
        seconds += TICK_S;
    }
    assert!(
        was > 0.98 && (seconds - 6.0).abs() < 0.05,
        "{was} {seconds}"
    );
    // Only then, with the next object in front of it, does it set out again.
    assert_eq!(
        spraying(&c).as_deref(),
        Some("object 2  ·  front  ·  getting there")
    );
    let at = spray_now(&c).unwrap();
    assert!(at.moved == 1.0 && !at.moving && at.coat == 2, "{at:?}");
    // Stopped in the middle of the conveyor's move, the move is held where it is and carried
    // on from there.
    spray_until(&mut c, &format!("object 2  ·  {moving}"));
    run(&mut c, 2.0);
    let then = spray_now(&c).unwrap().moved;
    assert!((then - (1.0 + 2.0 / 6.0)).abs() < 0.02, "{then}");
    tx.send(Command::Estop(true)).unwrap();
    run(&mut c, 3.0);
    c.publish();
    {
        let s = c.shared.lock().unwrap();
        let held = s.spray_at.unwrap();
        assert!(
            held.waiting && held.moving && (held.moved - then).abs() < 0.01,
            "{held:?}"
        );
    }
    tx.send(Command::Estop(false)).unwrap();
    run(&mut c, 0.05);
    let mut left = 0.0;
    while spraying(&c).is_some() {
        run(&mut c, TICK_S);
        left += TICK_S;
    }
    assert!(
        (left - 4.0).abs() < 0.2,
        "what was left of the move: {left} s"
    );
    assert!(said(&c, "Spray done: 2 objects. The arm is at rest.") && at_rest(&mut c, &rest));
}

// -- the arm is shown where the object hangs --------------------------------------------------

#[test]
fn shown_where_the_object_hangs_the_arm_paints_it_there() {
    use super::spray::layout;
    let (mut c, tx, rest) = ready_to_dance();
    let (g, _) = c.spray_geometry().unwrap();
    let automatic = board_of(&c);
    // The object really hangs nearer than the program would have hung it, lower, and off to
    // one side: the tool is driven until its tip touches the middle of its front.
    let (out, up, round) = (0.36f32, 0.17f32, 12.0f32.to_radians());
    let touching = g
        .pose([out * round.cos(), out * round.sin(), up])
        .expect("within reach");
    let targets: Vec<(u8, i32)> = g
        .ids()
        .into_iter()
        .zip(touching)
        .map(|(id, at)| (id, at.round() as i32))
        .collect();
    c.go_together(&targets, counts(60.0), false).unwrap();
    run(&mut c, 6.0);
    let base_there = pos(&c, 1);
    c.handle(Command::SprayTeach).unwrap();
    assert!(said(
        &c,
        "Spray: the object is taken to hang where the tool is: its front 36.0 cm out from the base, its middle 17.0 cm above the foot of the arm"
    ));
    let area = c.config.spray.clone();
    assert!(
        area.placed
            && (area.out_cm - 36.6).abs() < 0.25
            && (area.foot_cm - 8.0).abs() < 0.25
            && area.pan_from == area.pan_to,
        "{area:?}"
    );
    // The base now faces the object the way it stood, and the object is laid out there: its
    // front where the tip was, its middle as high.
    let (shown, notes) = c.spray_geometry().unwrap();
    assert!(notes.is_empty() && (shown.base.at - base_there as f32).abs() <= 2.0);
    let laid = layout(&shown, &c.config.spray).unwrap();
    let board = laid.board;
    assert!(laid.notes.is_empty(), "{:?}", laid.notes);
    assert!(
        (board.face(0) - out).abs() < 0.003
            && ((board.bottom() + board.top()) / 2.0 - up).abs() < 0.003
            && (board.top() - board.bottom() - 0.18).abs() < 1e-3,
        "{board:?}"
    );
    assert!(
        (board.centre - automatic.centre).abs() > 0.015
            && (board.bottom() - automatic.bottom()).abs() > 0.01,
        "not where the program would have hung it: {board:?} and {automatic:?}"
    );
    // And that is where it is painted: every stroke in front of that face, within it.
    c.config.spray.strokes = 2;
    c.config.spray.speed = 2;
    c.config.spray.coats = 1;
    tx.send(Command::Spray(true)).unwrap();
    run(&mut c, 0.05);
    let mut strokes = 0;
    while spraying(&c).is_some() {
        let leg = run_leg(&mut c, &shown, &board);
        if leg.name.contains("across") || leg.name.contains("up and down") {
            strokes += 1;
            let face = face_of(&leg.name).unwrap();
            assert!(
                leg.off_circle <= 0.006
                    && leg.most[1] <= board.across(face) / 2.0 + 0.004
                    && leg.least[1] >= -board.across(face) / 2.0 - 0.004
                    && leg.least[2] >= board.bottom() - 0.004
                    && leg.most[2] <= board.top() + 0.004,
                "{}: {:?} to {:?}",
                leg.name,
                leg.least,
                leg.most
            );
        }
    }
    assert!(strokes >= 12 && at_rest(&mut c, &rest));
    // Set back to Automatic, it is hung where the arm reaches best again; and Shown again,
    // where it was shown.
    c.handle(Command::SprayPlaced(false)).unwrap();
    assert!((board_of(&c).centre - automatic.centre).abs() < 1e-4);
    c.handle(Command::SprayPlaced(true)).unwrap();
    assert!((board_of(&c).centre - board.centre).abs() < 1e-4);
    // Shown somewhere the arm cannot paint (here: where the tool is at rest, folded up over
    // the base), it says so and nothing is changed.
    let before = c.config.spray.clone();
    let why = c.handle(Command::SprayTeach).err().map(|e| e.to_string());
    assert!(
        why.as_deref()
            .is_some_and(|w| w.contains("is not where this arm can paint")
                || w.starts_with("This arm cannot paint the object where it was shown to hang")),
        "{why:?}"
    );
    assert_eq!(c.config.spray, before);
    // Hung higher than the arm reaches all of, it paints what it reaches of it, and says so.
    c.config.spray.foot_cm = 16.0;
    let (shown, _) = c.spray_geometry().unwrap();
    let high = layout(&shown, &c.config.spray).unwrap();
    assert!(
        (high.board.bottom() - 0.16).abs() < 1e-3
            && high.board.top() <= 0.291
            && high.notes.iter().any(|n| n.starts_with(
                "The object hangs from 16.0 to 34.0 cm up where it was shown, and there this arm can paint from 16.0 to "
            )),
        "{:?} {:?}",
        high.board,
        high.notes
    );
}

// -- a move from one place to another -----------------------------------------------------------

#[test]
fn a_move_between_places_starts_and_stops_without_a_jerk() {
    use super::spray::Sweep;
    let dt = TICK_S;
    // A long move, which gets up to its speed and keeps it; and one too short to.
    for (top, push, plain) in [(0.8f32, 4.0f32, 1.45f32), (5.0, 4.0, 1.0)] {
        let sweep = Sweep {
            joints: vec![(1, 100.0, 1100.0), (2, 500.0, 300.0)],
            top,
            push,
            limit: 3000.0,
            ease: 0.16,
        };
        // It takes as long as the plain move (speed picked up steadily, kept, lost steadily)
        // and 0.16 s more, over which the corners of that are rounded off.
        assert!(
            (sweep.seconds() - plain - 0.16).abs() < 1e-3,
            "{}",
            sweep.seconds()
        );
        assert!(sweep.share(0.0) == 0.0 && (sweep.share(sweep.seconds()) - 1.0).abs() < 1e-5);
        let steps = (sweep.seconds() / dt).ceil() as usize + 2;
        let at: Vec<f32> = (0..=steps).map(|k| sweep.share(k as f32 * dt)).collect();
        let speed: Vec<f32> = at.windows(2).map(|w| (w[1] - w[0]) / dt).collect();
        let pick_up: Vec<f32> = speed.windows(2).map(|w| (w[1] - w[0]) / dt).collect();
        let fastest = speed.iter().copied().fold(0.0f32, f32::max);
        let hardest = pick_up.iter().map(|a| a.abs()).fold(0.0f32, f32::max);
        // Always onwards, never faster than its speed, never pushed harder than its ramp.
        assert!(speed.iter().all(|v| *v >= -1e-4), "it never goes back");
        assert!(
            fastest <= top.min((push * plain / 2.0).max(top.min(2.0))) * 1.02 || fastest <= 2.05,
            "{fastest}"
        );
        assert!(hardest <= push * 1.05, "{hardest}");
        // And the push itself comes on and goes off gradually: from one tick to the next it
        // changes by a sixteenth of the whole of it or so, where a plain move's changes by
        // all of it at once at each of its four corners.
        let jolt = pick_up
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0f32, f32::max);
        assert!(jolt <= push * 0.14, "{jolt} of {push}");
    }
    // The arm itself: on the way to the front of the object the shoulder's setpoint picks its
    // speed up and loses it as gradually, and all the joints arrive together.
    let (mut c, tx, _rest) = ready_to_dance();
    spray_briefly(&tx, 2, 1);
    run(&mut c, 0.05);
    spray_until(&mut c, "front  ·  getting there");
    let ramp = counts(super::spray::PACES[2].ramp);
    let mut speeds: Vec<[f32; 4]> = Vec::new();
    while spraying(&c).is_some_and(|doing| doing.contains("getting there")) {
        run(&mut c, TICK_S);
        speeds.push([1u8, 2, 3, 4].map(|id| c.joints[&id].axis.vel));
    }
    for j in 0..4 {
        let pick_up: Vec<f32> = speeds
            .windows(2)
            .map(|w| (w[1][j] - w[0][j]) / dt)
            .collect();
        let jolt = pick_up
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0f32, f32::max);
        let hardest = pick_up.iter().map(|a| a.abs()).fold(0.0f32, f32::max);
        assert!(
            hardest <= ramp * 1.1,
            "joint {}: {hardest} of {ramp}",
            j + 1
        );
        assert!(jolt <= ramp * 0.3, "joint {}: {jolt} of {ramp}", j + 1);
    }
    // (They all come to a stand within a tick or two of each other.)
    let last_moving = |j: usize| speeds.iter().rposition(|v| v[j].abs() > 1.0).unwrap_or(0);
    let ends: Vec<usize> = (0..4).map(last_moving).filter(|k| *k > 0).collect();
    assert!(
        ends.iter().max().unwrap() - ends.iter().min().unwrap() <= 8,
        "{ends:?}"
    );
}

// -- the object is turned, and the arm waits ----------------------------------------------------

#[test]
fn turned_by_hand_the_arm_waits_until_it_is_told_and_the_stop_holds_a_turn_where_it_is() {
    // Turned by hand: after the front the arm stands clear and waits, for as long as it takes.
    let (mut c, tx, rest) = ready_to_dance();
    c.handle(Command::SprayObject {
        wide_cm: 9.0,
        tall_cm: 18.0,
        thick_cm: 1.2,
        turn_s: 3.0,
        turn_by_hand: true,
        turn_clockwise: true,
        line_s: 10.0,
    })
    .unwrap();
    spray_briefly(&tx, 2, 1);
    run(&mut c, 0.05);
    assert!(said(
        &c,
        "It is turned and brought by hand: press the button when it has been, one object."
    ));
    // Told before it is waiting, nothing comes of it.
    spray_until(&mut c, "front  ·  across 1 of 2");
    tx.send(Command::SprayTurned).unwrap();
    let waiting = "turn the object so its left side faces the arm, then press Turn object";
    spray_until(&mut c, waiting);
    run(&mut c, 0.05);
    assert!(said(
        &c,
        "Spray: the arm is standing clear. Turn the object a quarter of the way round, then press Turn object (Spray tab)."
    ));
    let stood: Vec<i32> = (1..=6u8).map(|id| pos(&c, id)).collect();
    run(&mut c, 8.0);
    assert_eq!(spraying(&c).as_deref(), Some(waiting));
    let at = spray_now(&c).unwrap();
    assert!(
        at.turning && at.wants_turn && at.facing == 0.0 && at.place.is_none() && !at.waiting,
        "{at:?}"
    );
    for (id, was) in (1..=6u8).zip(&stood) {
        assert!((pos(&c, id) - was).abs() <= 6, "joint {id} stands still");
    }
    // Told the object has been turned, it goes on: the picture's object follows within a
    // second, and the arm sets out for the face that has come round.
    tx.send(Command::SprayTurned).unwrap();
    run(&mut c, 0.05);
    assert!(said(&c, "Spray: the object has been turned"));
    let at = spray_now(&c).unwrap();
    assert!(at.turning && !at.wants_turn, "{at:?}");
    run(&mut c, 0.5);
    let half = spray_now(&c).unwrap().facing;
    assert!(half > 0.4 && half < 0.7, "{half}");
    run(&mut c, 0.6);
    assert_eq!(spraying(&c).as_deref(), Some("left side  ·  getting there"));
    assert_eq!(spray_now(&c).unwrap().facing, 1.0);
    // And it waits again after every face, and at the end, back at rest, for the next object
    // to be brought: five presses to an object.
    let mut presses = 1;
    let mut seconds = 0.0;
    let mut brought = false;
    while let Some(at) = spray_now(&c) {
        assert!(seconds < 200.0);
        if at.wants_turn {
            if at.moving {
                // The last wait is not for a turn: the arm is at rest, the object is done.
                assert_eq!(
                    spraying(&c).as_deref(),
                    Some("bring the next object in front of the arm, then press Next object")
                );
                assert!(at_rest(&mut c, &rest) && !at.turning && at.moved == 0.0);
                brought = true;
            }
            run(&mut c, 0.5);
            tx.send(Command::SprayTurned).unwrap();
            presses += 1;
        }
        run(&mut c, 0.05);
        seconds += 0.05;
    }
    assert!(brought && presses == 5, "{presses}");
    assert!(said(
        &c,
        "Spray: this object is done and the arm is at rest. Bring the next object in front of the arm, then press Next object (Spray tab)."
    ));
    assert!(said(&c, "Spray done: one object. The arm is at rest.") && at_rest(&mut c, &rest));

    // Turning by itself, stopped in the middle of a turn: the turn is held where it is, and
    // carried on from there, not begun again.
    let (mut c, tx, _rest) = ready_to_dance();
    c.handle(Command::SprayObject {
        wide_cm: 9.0,
        tall_cm: 18.0,
        thick_cm: 1.2,
        turn_s: 4.0,
        turn_by_hand: false,
        turn_clockwise: true,
        line_s: 10.0,
    })
    .unwrap();
    spray_briefly(&tx, 2, 1);
    run(&mut c, 0.05);
    let turning = "the object is turning  ·  its left side comes round";
    spray_until(&mut c, turning);
    run(&mut c, 1.0);
    let then = spray_now(&c).unwrap().facing;
    assert!((then - 0.25).abs() < 0.02, "{then}");
    tx.send(Command::Estop(true)).unwrap();
    run(&mut c, 2.5);
    c.publish();
    {
        let s = c.shared.lock().unwrap();
        assert_eq!(s.spraying, Some(format!("{turning}  ·  on hold")));
        let held = s.spray_at.unwrap();
        assert!(
            held.waiting && held.turning && (held.facing - then).abs() < 0.01,
            "{held:?}"
        );
    }
    tx.send(Command::Estop(false)).unwrap();
    run(&mut c, 0.05);
    let mut left = 0.0;
    let mut was = then - 0.01;
    while spraying(&c).as_deref() == Some(turning) {
        let facing = spray_now(&c).unwrap().facing;
        assert!(facing >= was && facing <= 1.0, "{was} then {facing}");
        was = facing;
        run(&mut c, TICK_S);
        left += TICK_S;
    }
    assert!(
        (left - 3.0).abs() < 0.15,
        "what was left of the turn: {left} s"
    );
    assert_eq!(spraying(&c).as_deref(), Some("left side  ·  getting there"));
}

// -- each face keeps to itself ----------------------------------------------------------------------

#[test]
fn the_tool_never_leaves_the_face_it_is_painting_strokes_and_turns_alike() {
    use super::spray::picture;
    let (c, _tx) = {
        let (c, tx, _rest) = ready_to_dance();
        (c, tx)
    };
    // The board the tests are written round, and the panel as it comes; at every pace.
    for (wide_cm, tall_cm) in [(9.0f32, 18.0f32), (5.0, 21.0), (3.0, 10.0), (16.0, 20.0)] {
        for speed in 0..3 {
            let mut config = c.config.clone();
            config.spray.speed = speed;
            config.spray.wide_cm = wide_cm;
            config.spray.tall_cm = tall_cm;
            let pic = picture(&config).unwrap();
            let board = pic.board;
            let mut nearest = [f32::MAX; 4];
            for (face, place) in pic.places.iter().enumerate() {
                let across = place.sheet.across;
                for (which, road) in place.roads.iter().enumerate() {
                    for stretch in &road.stretches {
                        for (u, z) in &stretch.points {
                            // Never above the top of the object or below its foot, and never
                            // beyond either edge of the face: not a stroke, and not a turn.
                            assert!(
                                *z >= board.bottom() - 1e-4 && *z <= board.top() + 1e-4,
                                "{wide_cm} cm, pace {speed}, face {face}: {z} up, for {} to {}",
                                board.bottom(),
                                board.top()
                            );
                            let out = (-u).max(u - across);
                            assert!(
                                out < 1e-4,
                                "{wide_cm} cm, pace {speed}, face {face}, road {which}: {:.1} mm past the edge",
                                out * 1000.0
                            );
                            if which == 0 && !stretch.stroke {
                                nearest[face] = nearest[face].min(-out);
                            }
                        }
                        // A stroke stops short of the edges, by what its turn needs and never
                        // more than 1.5 cm; and a stroke up or down is within the heights
                        // painted, its turn within the object's own.
                        if stretch.stroke {
                            let (a, b) = (stretch.points[0], *stretch.points.last().unwrap());
                            let short = a.0.min(b.0).min(across - a.0.max(b.0));
                            assert!(
                                short > 0.001 && short <= 0.0151 + across * 0.5,
                                "{wide_cm} cm, face {face}, road {which}: {short}"
                            );
                            assert!(
                                a.1.min(b.1) >= board.low - 1e-4
                                    && a.1.max(b.1) <= board.high + 1e-4
                            );
                        }
                    }
                }
            }
            // The turns between strokes across come right up to the edge of a wide face (so
            // the whole of it is covered), and a narrow face has no such turns at all.
            for face in [0, 2] {
                assert!(
                    nearest[face] < 0.001,
                    "{wide_cm} cm, pace {speed}: the turns stop {:.1} mm short of the edge of face {face}",
                    nearest[face] * 1000.0
                );
            }
            assert!(nearest[1] == f32::MAX && nearest[3] == f32::MAX);
        }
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
        .contains("up and down 1 of 2")
    {
        assert!(took < 1.0, "still at {:?}", spraying(&c));
        run(&mut c, TICK_S);
        took += TICK_S;
    }
}

// -- the servos' own response registers ------------------------------------------------------------

#[test]
fn the_response_registers_are_set_kept_and_put_back_after_a_servo_loses_power() {
    let (mut c, tx, _rest) = ready_to_dance();
    let regs = |c: &mut Controller, id: u8| {
        let s = sim(c).servo(id);
        (
            s.regs[REG_MAX_ACCELERATION as usize],
            s.regs[REG_HIDDEN_RAMP as usize],
        )
    };
    // As it comes: LeRobot's 254 in 85, the factory 20 in 81, and goals streamed with 254.
    for id in 1..=6u8 {
        assert_eq!(regs(&mut c, id), (254, 20), "servo {id}");
    }
    tx.send(Command::Jog {
        id: 1,
        direction: 1,
    })
    .unwrap();
    run(&mut c, 0.2);
    tx.send(Command::Jog {
        id: 1,
        direction: 0,
    })
    .unwrap();
    run(&mut c, 0.3);
    assert_eq!(sim(&mut c).servo(1).regs[REG_ACCELERATION as usize], 254);
    // Fast response: 0 and 1, and goals streamed with no ramp, at once and without letting go.
    let mut config = c.config.clone();
    config.fast_response = true;
    tx.send(Command::SetConfig(config)).unwrap();
    run(&mut c, 0.05);
    for id in 1..=6u8 {
        assert_eq!(regs(&mut c, id), (0, 1), "servo {id}");
        assert!(c.holding(id), "servo {id} was let go");
    }
    assert!(said(&c, "Fast response on"));
    tx.send(Command::Jog {
        id: 1,
        direction: -1,
    })
    .unwrap();
    run(&mut c, 0.2);
    tx.send(Command::Jog {
        id: 1,
        direction: 0,
    })
    .unwrap();
    run(&mut c, 0.3);
    assert_eq!(sim(&mut c).servo(1).regs[REG_ACCELERATION as usize], 0);
    // A servo that lost power for a moment has its factory values back: they are found and put
    // right within the round of looks (one servo every three seconds), and said.
    {
        let s = sim(&mut c).servo(3);
        s.regs[REG_MAX_ACCELERATION as usize] = 50;
        s.regs[REG_HIDDEN_RAMP as usize] = 20;
    }
    run(&mut c, 6.0 * 3.0 + 0.5);
    assert_eq!(regs(&mut c, 3), (0, 1));
    assert!(said(
        &c,
        "elbow_flex had its factory response settings back"
    ));
    // And a servo that is held again (after it cut out) gets them on the spot.
    {
        let s = sim(&mut c).servo(2);
        s.regs[REG_MAX_ACCELERATION as usize] = 50;
        s.regs[REG_HIDDEN_RAMP as usize] = 20;
    }
    c.set_torque(2, true).unwrap();
    assert_eq!(regs(&mut c, 2), (0, 1));
    // Off again: 85 as every version has had it, and 81 put back to what the servo had before.
    let mut config = c.config.clone();
    config.fast_response = false;
    tx.send(Command::SetConfig(config)).unwrap();
    run(&mut c, 0.05);
    for id in 1..=6u8 {
        assert_eq!(regs(&mut c, id), (254, 20), "servo {id}");
    }
    // With Fast response never on, 81 is never touched, whatever it holds.
    let (mut c, _tx, _rest) = ready_to_dance();
    sim(&mut c).servo(4).regs[REG_HIDDEN_RAMP as usize] = 33;
    c.set_torque(4, true).unwrap();
    run(&mut c, 20.0);
    assert_eq!(regs(&mut c, 4), (254, 33));
}

#[test]
fn servos_with_phase_bits_2_and_3_set_as_the_so101s_come_are_sent_counts_a_second() {
    // The SO-101 this program drives came with Phase bits 2 and 3 set on every servo. A version
    // read those as "goal speed in fifties" and "0 means stand", sent its goal speeds to suit,
    // and the arm all but stood still. Goal speeds go out in counts a second, whatever the Phase.
    let (mut c, tx, rest) = ready_to_dance();
    // (Gliding comes switched off: here it is switched on.)
    c.config.spray.glide = true;
    for id in 1..=6u8 {
        assert_eq!(sim(&mut c).servo(id).regs[REG_PHASE as usize], 0b1100);
        c.refresh_registers(id);
    }
    assert!(!said(&c, "count goal speed"));
    let speed_of = |c: &mut Controller, id: u8| {
        let regs = &sim(c).servo(id).regs;
        u16::from_le_bytes([
            regs[REG_GOAL_VELOCITY as usize],
            regs[REG_GOAL_VELOCITY as usize + 1],
        ])
    };
    // A key: as fast as it can (0), and it moves.
    let before = pos(&c, 1);
    tx.send(Command::Jog {
        id: 1,
        direction: 1,
    })
    .unwrap();
    run(&mut c, 0.5);
    assert_eq!(speed_of(&mut c, 1), 0);
    tx.send(Command::Jog {
        id: 1,
        direction: 0,
    })
    .unwrap();
    run(&mut c, 0.3);
    assert!((pos(&c, 1) - before).abs() > 300, "it hardly moved");
    // A stroke: the joint's own speed in counts a second (hundreds, not a handful).
    spray_briefly(&tx, 3, 1);
    run(&mut c, 0.05);
    spray_until(&mut c, "front  ·  across 1 of 3");
    run(&mut c, 0.3);
    assert!(speed_of(&mut c, 1) > 100, "{}", speed_of(&mut c, 1));
    let seen = spray_out(&mut c);
    assert_eq!(
        seen.last().map(String::as_str),
        Some("the conveyor is moving  ·  the next object comes in")
    );
    assert!(!c.glide_refused && !said(&c, "cannot get to its place") && at_rest(&mut c, &rest));
}

// -- moves it makes by itself are not fast at the tool -------------------------------------------

#[test]
fn a_move_the_arm_makes_by_itself_keeps_the_tool_under_a_quarter_of_a_metre_a_second() {
    let (mut c, tx, _rest) = ready_to_dance();
    let (g, _) = c.spray_geometry().unwrap();
    // Out to where the spray starts at the front, at the fastest pace's travel speed...
    let pic = super::spray::picture(&c.config).unwrap();
    let place = &pic.places[0];
    let far = g
        .pose(place.sheet.point(place.roads[0].stretches[0].points[0]))
        .unwrap();
    let targets: Vec<(u8, i32)> = g
        .ids()
        .into_iter()
        .zip(far)
        .map(|(id, at)| (id, at.round() as i32))
        .collect();
    // ...and back to rest, at the speed a fault sends it there; then the same with Rest.
    for (n, how) in ["out", "to rest", "out again", "Rest"]
        .into_iter()
        .enumerate()
    {
        match n {
            0 | 2 => c.go_together(&targets, counts(110.0), false).unwrap(),
            1 => c
                .go_together(&c.rest_targets(), counts(FAULT_REST_DEG_S), false)
                .unwrap(),
            _ => tx.send(Command::GoRest).unwrap(),
        }
        let mut fastest = 0.0f32;
        let mut before = tool_at(&c, &g);
        let mut seconds = 0.0;
        while seconds < 1.0 || (1..=4u8).any(|id| c.joints[&id].axis.moving()) {
            assert!(seconds < 20.0, "{how} never ended");
            run(&mut c, TICK_S);
            seconds += TICK_S;
            let now = tool_at(&c, &g);
            let v = ((now.0 - before.0).powi(2)
                + (now.1 - before.1).powi(2)
                + (now.2 - before.2).powi(2))
            .sqrt()
                / TICK_S;
            fastest = fastest.max(v);
            before = now;
        }
        run(&mut c, 0.5);
        println!(
            "{how}: the tool at {:.2} m/s at the fastest, {seconds:.1} s",
            fastest
        );
        // (A servo overshoots its setpoint a little on the way: some spare is allowed.)
        assert!(fastest <= AUTO_TOOL_M_S * 1.1, "{how}: {fastest} m/s");
    }
}

// -- how closely it keeps to its mark, loop by loop -------------------------------------------------

/// So many loops of the spray on such an arm; how closely the tool kept to its mark at each place
/// in each, as the spray itself measured it.
fn loop_by_loop(
    build: Build,
    speed: usize,
    loops: u32,
    learn: bool,
) -> Vec<[crate::controller::PlaceStats; 4]> {
    let (mut c, tx, _rest) = ready_to_dance();
    c.config.spray.glide = build.glide;
    c.config.spray.learn = learn;
    for id in 1..=4u8 {
        sim(&mut c).servo(id).regs[REG_P_GAIN as usize] = build.p_gain;
    }
    tx.send(Command::SpraySettings {
        strokes: 12,
        speed,
        coats: loops,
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
    let (g, _) = c.spray_geometry().unwrap();
    let mut out = Vec::new();
    let mut seconds = 0.0;
    let mut seen = 0;
    loop {
        let stats = match &c.program {
            Program::Spray(s) => Some(s.stats()),
            _ => None,
        };
        if let Some((n, last)) = stats.and_then(|s| s.last) {
            if n > seen {
                seen = n;
                out.push(last);
            }
        }
        if stats.is_none() {
            break;
        }
        assert!(seconds < 200.0 * loops as f32, "it never ended");
        if build.heavy {
            weigh(&mut c, &g);
        }
        run(&mut c, TICK_S);
        seconds += TICK_S;
    }
    // (The last loop's numbers are in the log line it ended with.)
    assert!(said(
        &c,
        &format!("Spray, loop {loops}: how far the tool was from its mark: front ")
    ));
    assert!(!said(&c, "cannot get to its place"));
    out
}

#[test]
fn each_loop_learns_from_the_one_before_and_keeps_closer_to_its_mark() {
    let heavy_soft = Build {
        p_gain: 16,
        heavy: true,
        glide: true,
    };
    let learning = loop_by_loop(heavy_soft, 1, 4, true);
    let not = loop_by_loop(heavy_soft, 1, 4, false);
    assert_eq!(
        learning.len(),
        3,
        "the fourth loop's numbers are only in the log"
    );
    for (n, (a, b)) in learning.iter().zip(&not).enumerate() {
        let line = |places: &[crate::controller::PlaceStats; 4]| {
            places
                .iter()
                .map(|p| format!("{:.1}/{:.1}/{}", p.mean_mm, p.worst_mm, p.stutters))
                .collect::<Vec<_>>()
                .join("  ")
        };
        println!(
            "loop {}: learning {}   not learning {}",
            n + 1,
            line(a),
            line(b)
        );
    }
    for place in 0..4 {
        let (first, third) = (learning[0][place].mean_mm, learning[2][place].mean_mm);
        // Without learning, every loop is about as good as the first (not quite: how far
        // ahead each joint is told, and how much of the pace this soft, heavy arm keeps, are
        // found over the first loops and kept, and settle a little off); with it, the third
        // is much better.
        // (The first loop is the odd one on this arm: part of it is run more slowly while
        // the pace it keeps is being found, and so a little nearer its mark.)
        assert!((not[2][place].mean_mm - not[0][place].mean_mm).abs() < 1.5);
        assert!((not[2][place].mean_mm - not[1][place].mean_mm).abs() < 0.5);
        // (Place by place it is never worse; taken together it is much better: see below.
        // On this arm the pace it keeps is still being found over the first loops, and a
        // face painted at another pace than the last time has less to go by.)
        assert!(third < first + 0.2, "place {place}: {first} then {third}");
        assert!(learning[2][place].worst_mm <= learning[0][place].worst_mm + 1.5);
    }
    let all = |n: usize| learning[n].iter().map(|p| p.mean_mm).sum::<f32>() / 4.0;
    assert!(all(2) < all(0) * 0.75, "{} then {}", all(0), all(2));
}

// -- writing out ----------------------------------------------------------------------------------------

#[test]
fn a_session_is_written_tick_by_tick_without_holding_up_the_loop() {
    let (mut c, tx, _rest) = ready_to_dance();
    tx.send(Command::Record(true)).unwrap();
    run(&mut c, 0.05);
    let path = std::path::PathBuf::from(c.recorder.as_ref().unwrap().path.clone());
    spray_briefly(&tx, 3, 1);
    run(&mut c, 0.05);
    spray_until(&mut c, "front  ·  across 2 of 3");
    let began = std::time::Instant::now();
    run(&mut c, 1.0);
    let took = began.elapsed();
    tx.send(Command::Record(false)).unwrap();
    run(&mut c, 0.05);
    assert!(c.recorder.is_none() && said(&c, "Recording stopped: "));
    let text = std::fs::read_to_string(&path).unwrap();
    let mut lines = text.lines();
    let header: Vec<&str> = lines.next().unwrap().split(',').collect();
    assert_eq!(
        &header[..5],
        &["time_s", "program", "place", "road", "along_m"]
    );
    assert!(header.contains(&"elbow_flex_read") && header.contains(&"off_mm"));
    let rows: Vec<Vec<&str>> = lines.map(|l| l.split(',').collect()).collect();
    assert!(rows.len() > 150, "{}", rows.len());
    assert!(rows.iter().all(|r| r.len() == header.len()));
    // On a stroke: where on the road, and how far the tool is from its mark.
    let on_road: Vec<&Vec<&str>> = rows.iter().filter(|r| r[1].contains("across ")).collect();
    assert!(on_road.len() > 50, "{}", on_road.len());
    let off: f32 = on_road.last().unwrap()[header.len() - 1].parse().unwrap();
    assert!(off < 10.0, "{off}");
    // A second's worth of ticks, written as well, in well under a second of the loop's time.
    assert!(took.as_secs_f32() < 0.5, "{took:?}");
    let _ = std::fs::remove_file(path);
}

#[test]
fn the_calibration_is_written_in_lerobots_format() {
    let (c, _tx, _rest) = ready_to_dance();
    let text = crate::record::lerobot_calibration(&c.config, &c.views).unwrap();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    let motors = json.as_object().unwrap();
    assert_eq!(motors.len(), 6);
    for cal in &c.config.servos {
        let m = &motors[&cal.name];
        assert_eq!(m["id"], cal.id as u64);
        assert_eq!(m["drive_mode"], 0);
        let (lo, hi) = (
            m["range_min"].as_i64().unwrap(),
            m["range_max"].as_i64().unwrap(),
        );
        if cal.free_rotation {
            assert_eq!((lo, hi), (0, 4095));
        } else {
            // The same travel, its middle at the middle of the scale as LeRobot has it.
            assert_eq!(
                hi - lo,
                (cal.max_counts - cal.min_counts) as i64,
                "{}",
                cal.name
            );
            let shift = (cal.zero_counts - 2047) as i64;
            assert_eq!(lo, cal.min_counts as i64 - shift);
            assert_eq!(
                m["homing_offset"].as_i64().unwrap(),
                cal.zero_offset.unwrap() as i64 + shift
            );
        }
    }
}

#[test]
fn a_hand_calibration_whose_reading_went_round_the_end_of_the_scale_is_refused() {
    let (mut c, _tx) = uncalibrated(STOPS);
    c.begin_hand_calibration(false).unwrap();
    // The shoulder moved from end to end, but its reading went from 3800 over the top to 300 on
    // the way: as recorded, nearly the whole scale.
    c.sweeping.insert(2, (40, 4054));
    c.sweeping.insert(1, (900, 3100));
    c.save_hand_calibration().unwrap();
    assert!(c.config.find(1).unwrap().calibrated);
    assert!(!c.config.find(2).unwrap().calibrated);
    assert!(said(&c, "shoulder_lift (measured 353°, more than a joint like this has: its reading went round the end of the scale"));
}

#[test]
#[ignore]
fn print_what_learning_does_over_many_loops() {
    for (name, p_gain, heavy) in [
        ("as it comes", 32, false),
        ("heavy and set to Smooth", 16, true),
    ] {
        for speed in [0usize, 1, 2] {
            let learn = std::env::var("NOLEARN").is_err();
            let loops = loop_by_loop(
                Build {
                    p_gain,
                    heavy,
                    glide: true,
                },
                speed,
                7,
                learn,
            );
            let line: Vec<String> = loops
                .iter()
                .map(|l| {
                    let mean = l.iter().map(|p| p.mean_mm).fold(0.0, f32::max);
                    let worst = l.iter().map(|p| p.worst_mm).fold(0.0, f32::max);
                    let stutters: u32 = l.iter().map(|p| p.stutters).sum();
                    format!("{mean:.1}/{worst:.1}/{stutters}")
                })
                .collect();
            println!("{name}, pace {speed}: {}", line.join("  "));
        }
    }
}

// -- an arm with less than its full supply --------------------------------------------------------

/// The spray on the panel as it comes, at the fastest pace, on an arm with weight on it whose
/// servos read so many volts: per object, how far the tool was from its mark on the average and
/// at the most (mm), the hardest any joint that carries the tool was jolted on a stroke and on
/// a move between (the most its speed changed within a twentieth of a second, degrees a second),
/// and how long the object took. And the controller as it was left.
fn sprayed_on_a_supply_of(volts: f32, objects: u32) -> (Vec<[f32; 5]>, Controller) {
    use super::spray::{picture, skeleton};
    let (mut c, tx, _rest) = ready_to_dance();
    c.config.spray.wide_cm = 5.0;
    c.config.spray.tall_cm = 21.0;
    for id in 1..=6u8 {
        sim(&mut c).servo(id).volts = volts;
    }
    // (Long enough for the supply to be read.)
    run(&mut c, 3.0);
    spray_briefly(&tx, 16, objects);
    run(&mut c, 0.05);
    let pic = picture(&c.config).unwrap();
    let (g, _) = c.spray_geometry().unwrap();
    let mut out: Vec<[f32; 5]> = Vec::new();
    let (mut sum, mut n, mut most) = (0.0f32, 0usize, 0.0f32);
    let (mut jolt, mut seconds) = ([0.0f32; 2], 0.0f32);
    let mut speeds: std::collections::VecDeque<[f32; 4]> = Default::default();
    let mut was = g.ids().map(|id| sim(&mut c).servo(id).shaft);
    let mut object = 1;
    while let Some(at) = spray_now(&c) {
        assert!(seconds < 400.0, "it never ended");
        if at.coat != object {
            out.push([sum / n.max(1) as f32, most, jolt[0], jolt[1], seconds]);
            (sum, n, most, jolt, seconds) = (0.0, 0, 0.0, [0.0; 2], 0.0);
            object = at.coat;
        }
        if let (Some(place), Some((road, along))) = (at.place, at.along) {
            let spot = &pic.places[place];
            let mark = spot.sheet.point(spot.roads[road].at(along).unwrap());
            let tip = skeleton(g.angles(g.ids().map(|id| pos(&c, id) as f32)))[4];
            let off = (0..3)
                .map(|k| (mark[k] - tip[k]).powi(2))
                .sum::<f32>()
                .sqrt()
                * 1000.0;
            sum += off;
            n += 1;
            most = most.max(off);
        }
        weigh(&mut c, &g);
        run(&mut c, TICK_S);
        seconds += TICK_S;
        // How fast each joint is really going (over three ticks, which takes the encoder's
        // steps out), and how much that has changed in a twentieth of a second.
        let now = g.ids().map(|id| sim(&mut c).servo(id).shaft);
        let speed: [f32; 4] = std::array::from_fn(|k| (now[k] - was[k]) / TICK_S * 360.0 / 4096.0);
        was = now;
        speeds.push_back(speed);
        if speeds.len() > 8 {
            speeds.pop_front();
        }
        if speeds.len() == 8 {
            let mean =
                |from: usize, k: usize| (from..from + 3).map(|i| speeds[i][k]).sum::<f32>() / 3.0;
            let kind = if at.along.is_some() { 0 } else { 1 };
            for k in 0..4 {
                jolt[kind] = jolt[kind].max((mean(5, k) - mean(0, k)).abs());
            }
        }
    }
    out.push([sum / n.max(1) as f32, most, jolt[0], jolt[1], seconds]);
    (out, c)
}

#[test]
fn on_a_supply_that_sags_the_arm_is_run_at_the_pace_it_keeps_and_is_not_jolted() {
    // The arm this was written for reads 4.1 to 4.4 V on servos rated at 7.4 (its supply is
    // 5 V and sags). At that it has well under half the speed to lift itself with that the
    // fastest pace asks. Sent at that pace all the same (as it was up to beta.39) each joint
    // fell behind, ran flat out after its setpoint and stopped with a jolt when it caught up,
    // stroke after stroke: the tool was up to 6 cm off its mark and the joints' speed changed
    // by 35 to 65 degrees a second within a twentieth of a second.
    let (weak, c) = sprayed_on_a_supply_of(4.2, 2);
    for (n, [mean, most, on_strokes, on_moves, seconds]) in weak.iter().enumerate() {
        println!("4.2 V, object {}: the tool {mean:.1} mm from its mark on the average, {most:.1} at the most; jolted by {on_strokes:.0}°/s on a stroke, {on_moves:.0} on a move; {seconds:.0} s", n + 1);
    }
    assert!(said(&c, "so the arm starts at"));
    assert!(!said(&c, "cannot get to its place") && !said(&c, "fell behind"));
    // It is run at the share of the pace it keeps up with, found from the arm itself, and
    // that is kept for the next spray.
    let (_, _, keeps) = c.spray_keeps.unwrap();
    assert!(keeps.iter().all(|k| (0.25..0.85).contains(k)), "{keeps:?}");
    assert_eq!(c.config.spray.kept, c.spray_keeps);
    // So it keeps to its mark, the first object and after; and nothing jolts.
    for [mean, most, on_strokes, on_moves, _] in &weak {
        assert!(
            *mean <= 1.8 && *most <= 16.0,
            "{mean} mm, {most} at the most"
        );
        assert!(
            *on_strokes <= 28.0 && *on_moves <= 30.0,
            "{on_strokes}, {on_moves}"
        );
    }
    // An arm with the supply it comes with is not slowed for it: it takes less time.
    let (full, c) = sprayed_on_a_supply_of(5.1, 2);
    for (n, [mean, most, on_strokes, on_moves, seconds]) in full.iter().enumerate() {
        println!("5.1 V, object {}: the tool {mean:.1} mm from its mark on the average, {most:.1} at the most; jolted by {on_strokes:.0}°/s on a stroke, {on_moves:.0} on a move; {seconds:.0} s", n + 1);
    }
    assert!(!said(&c, "so the arm starts at"));
    assert!(
        full[1][4] < weak[1][4] - 8.0,
        "{} s against {}",
        full[1][4],
        weak[1][4]
    );
}

#[test]
fn the_share_of_the_pace_an_arm_starts_at_falls_faster_than_its_supply() {
    use super::spray::first_share;
    // With what it comes with, or more, or a supply that was not read: all of it.
    assert_eq!(first_share(5.0), 1.0);
    assert_eq!(first_share(5.3), 1.0);
    assert_eq!(first_share(12.1), 1.0);
    assert_eq!(first_share(0.0), 1.0);
    // Sagging: less, and less than in proportion (lifting the arm takes its share first).
    let (a, b, d) = (first_share(4.6), first_share(4.2), first_share(3.8));
    assert!(a < 0.92 && a > b && b > d && d >= 0.2, "{a} {b} {d}");
    assert!(b < 4.2 / 5.0 - 0.2, "{b}");
    // A twelve-volt arm is measured against twelve volts.
    assert!(first_share(11.0) < 1.0 && first_share(11.0) > 0.7);
}

#[test]
fn a_gripper_that_cannot_shut_is_not_left_pushing_every_time() {
    // Something is held in the gripper (a pen, a can): it cannot shut as far as it rests.
    let (mut c, tx, _rest) = ready_to_dance();
    let (lo, hi) = sim(&mut c).servo(6).stops.unwrap();
    sim(&mut c).servo(6).stops = Some((lo + 260.0, hi));
    run(&mut c, 0.5);
    spray_briefly(&tx, 3, 1);
    run(&mut c, 0.05);
    // How long each opening and each shutting of the gripper takes, and how hard the gripper
    // is pushing when it has shut.
    let (mut opens, mut shuts): (Vec<f32>, Vec<(f32, i32)>) = (Vec::new(), Vec::new());
    let (mut t, mut doing_what) = (0.0f32, None::<(bool, f32)>);
    while let Some(doing) = spraying(&c) {
        assert!(t < 300.0);
        let now = if doing.contains("closing the gripper") {
            Some(true)
        } else if doing.contains("opening the gripper") {
            Some(false)
        } else {
            None
        };
        if doing_what.map(|d| d.0) != now {
            if let Some((shutting, since)) = doing_what {
                if shutting {
                    let load = c.views.iter().find(|v| v.id == 6).unwrap().load;
                    shuts.push((t - since, load_percent(load)));
                } else {
                    opens.push(t - since);
                }
            }
            doing_what = now.map(|shutting| (shutting, t));
        }
        run(&mut c, TICK_S);
        t += TICK_S;
    }
    println!("opening {opens:?}, shutting {shuts:?}");
    assert_eq!((opens.len(), shuts.len()), (4, 4), "once a face");
    // It was found out on the way to rest, before the first face (a joint standing still for
    // a second with its goal beyond it). From then on it is sent only as far as it got, less
    // a little: shutting takes no longer than opening does, and it does not stand there
    // pushing.
    for ((took, load), open) in shuts.iter().zip(&opens) {
        // (Opening is quicker than it was, and the last of the way to a stop is not.)
        assert!(*took <= open + 0.5 && *load < 35, "{shuts:?} {opens:?}");
    }
    let stop = sim(&mut c).servo(6).stops.unwrap().0;
    let shaft = sim(&mut c).servo(6).shaft;
    assert!(
        shaft > stop + 10.0 && shaft < stop + 40.0,
        "{shaft} by a stop at {stop}"
    );
    let told = {
        let s = c.shared.lock().unwrap();
        s.log
            .iter()
            .filter(|l| l.text.contains("stopped short of where it is sent"))
            .count()
    };
    assert_eq!(told, 1);
    assert!(!said(&c, "cannot get to its place"));
}

// -- the picture and the arm are one ---------------------------------------------------------------

#[test]
fn the_mark_stands_still_for_a_joint_that_does_not_come_and_the_pass_is_given_up_not_painted() {
    use super::spray::{picture, skeleton};
    let (mut c, tx, rest) = ready_to_dance();
    let (g, _) = c.spray_geometry().unwrap();
    spray_briefly(&tx, 4, 1);
    run(&mut c, 0.05);
    let pic = picture(&c.config).unwrap();
    // How far the tool's tip is from its mark, by what the servos read; and what the spray
    // itself says of that.
    let off = |c: &Controller| -> Option<(f32, f32, f32)> {
        let at = spray_now(c)?;
        let (place, (road, along)) = (at.place?, at.along?);
        let spot = &pic.places[place];
        let mark = spot.sheet.point(spot.roads[road].at(along)?);
        let tip = skeleton(g.angles(g.ids().map(|id| pos(c, id) as f32)))[4];
        let d = (0..3)
            .map(|k| (mark[k] - tip[k]).powi(2))
            .sum::<f32>()
            .sqrt();
        Some((along, d, at.off?))
    };
    // On the first stroke up the front the elbow comes up against something and stops.
    spray_until(&mut c, "front  ·  up and down 1 of");
    run(&mut c, 0.25);
    let (before, _, said_off) = off(&c).unwrap();
    assert!(said_off < 0.01, "{said_off}");
    sim(&mut c).servo(3).jammed = true;
    // The plan does not go on without it: the mark comes to a stand within what a joint may
    // be behind, and stays there. What the spray tells the picture of how far the tool is
    // from its mark is what it is.
    run(&mut c, 0.6);
    let (stood, away, told) = off(&c).unwrap();
    run(&mut c, 0.5);
    let (still, _, _) = off(&c).unwrap();
    assert!(stood - before < 0.06, "it went {} m on", stood - before);
    assert!(still - stood < 0.002, "it crept {} m on", still - stood);
    assert!(
        (away - told).abs() < 0.004 && away > 0.005,
        "{away} m, told as {told}"
    );
    assert!(!said(&c, "cannot get to its place"));
    // After a second and a half of that it is given up: said, with what the servo says of
    // itself and where the tool was, and the spray goes on from the next pass.
    let seen = spray_until(&mut c, "going back to up and down 2 of");
    assert!(seen.len() <= 4, "{seen:?}");
    assert!(said(&c, "elbow_flex cannot get to its place in the spray"));
    assert!(said(&c, "pushing with") && said(&c, "cm up. That pass is left unpainted"));
    // Free again, the arm does the rest; and the whole of it ends at rest as ever.
    sim(&mut c).servo(3).jammed = false;
    let rest_of_it = spray_out(&mut c);
    assert!(rest_of_it
        .iter()
        .any(|n| n.contains("back  ·  up and down 1 of")));
    assert!(at_rest(&mut c, &rest));
}

#[test]
fn a_pass_a_joint_lets_go_on_three_times_is_left_out_and_the_spray_goes_on() {
    let (mut c, tx, rest) = ready_to_dance();
    spray_briefly(&tx, 4, 1);
    run(&mut c, 0.05);
    // The shoulder lets go on the second stroke across, every time the arm comes to it.
    for time in 1..=3 {
        spray_until(&mut c, "front  ·  across 2 of 4");
        run(&mut c, 0.08);
        sim(&mut c).write(2, REG_TORQUE_ENABLE, &[0]).unwrap();
        spray_until(&mut c, "waiting for shoulder_lift");
        let given_up = said(&c, "for the third time on this pass");
        assert_eq!(given_up, time == 3, "the {time}. time");
        // (It is held again by itself.)
        let seen = spray_until(&mut c, "going back to across");
        assert!(
            seen.last().unwrap().contains(if time < 3 {
                "going back to across 2 of 4"
            } else {
                "going back to across 3 of 4"
            }),
            "{seen:?}"
        );
    }
    assert!(said(
        &c,
        "That pass is left unpainted; the spray waits for the joint, then goes on from the next."
    ));
    // The rest is done as ever.
    let rest_of_it = spray_out(&mut c);
    assert!(rest_of_it
        .iter()
        .any(|n| n.contains("front  ·  across 4 of 4")));
    assert!(at_rest(&mut c, &rest));
}

#[test]
fn a_joint_that_is_behind_is_not_held_to_the_speed_of_a_plan_that_waits_for_it() {
    // With goals that glide, each goal goes out with the speed its joint's setpoint is going
    // at. A joint that had fallen behind was held to that speed all the same: it could close
    // on its setpoint only as fast as the setpoint itself went, and when the plan slowed down
    // to wait for it, hardly at all.
    let (mut c, tx, _rest) = ready_to_dance();
    c.config.spray.glide = true;
    spray_briefly(&tx, 4, 1);
    run(&mut c, 0.05);
    spray_until(&mut c, "front  ·  up and down 1 of");
    run(&mut c, 0.25);
    // The elbow is held up for a moment, and falls behind.
    sim(&mut c).servo(3).jammed = true;
    run(&mut c, 0.5);
    sim(&mut c).servo(3).jammed = false;
    let behind = |c: &Controller| {
        let joint = &c.joints[&3];
        (joint.axis.pos - pos(c, 3) as f32).abs() * 360.0 / 4096.0
    };
    let was = behind(&c);
    assert!(was > 3.0, "{was}° behind");
    // Its next goal carries a speed that lets it catch up, though the plan stands still.
    run(&mut c, 0.02);
    let speed = {
        let regs = &sim(&mut c).servo(3).regs;
        u16::from_le_bytes([
            regs[REG_GOAL_VELOCITY as usize],
            regs[REG_GOAL_VELOCITY as usize + 1],
        ])
    } as f32
        * 360.0
        / 4096.0;
    assert!(
        speed >= (was - 2.5) * 8.0,
        "sent at {speed}°/s, {was}° behind"
    );
    // And it does: a few tenths of a second on, the tool is on its mark again and the stroke
    // goes on.
    let off = spray_now(&c).unwrap().off.unwrap();
    assert!(off > 0.015, "{off} m off");
    run(&mut c, 0.4);
    let (at, off) = {
        let now = spray_now(&c).unwrap();
        (now.along.unwrap().1, now.off.unwrap())
    };
    assert!(off < 0.006, "{off} m off still");
    run(&mut c, 0.2);
    assert!(spray_now(&c).unwrap().along.unwrap().1 > at + 0.01);
    assert!(!said(&c, "cannot get to its place") && !c.glide_refused);
}

/// (For looking into how the arm is driven: one object's loop written out tick by tick. Set
/// DUMP to a path; VOLTS, STROKES, SPEED, HEAVY, WIDE, TALL as wanted.)
#[test]
#[ignore]
fn dump_a_loop_tick_by_tick() {
    use std::io::Write;
    let env = |k: &str, d: f32| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    let path = std::env::var("DUMP").unwrap_or("/tmp/dump39.csv".into());
    let (mut c, tx, _rest) = ready_to_dance();
    c.config.spray.wide_cm = env("WIDE", 5.0);
    c.config.spray.tall_cm = env("TALL", 21.0);
    let volts = env("VOLTS", 7.4);
    for id in 1..=6u8 {
        sim(&mut c).servo(id).volts = volts;
    }
    run(&mut c, 3.0);
    let heavy = env("HEAVY", 1.0) > 0.5;
    tx.send(Command::SpraySettings {
        strokes: env("STROKES", 16.0) as usize,
        speed: env("SPEED", 2.0) as usize,
        coats: env("COATS", 1.0) as u32,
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
    let (g, _) = c.spray_geometry().unwrap();
    let mut out = std::io::BufWriter::new(std::fs::File::create(&path).unwrap());
    let mut t = 0.0f32;
    while let Some(doing) = spraying(&c) {
        assert!(t < 900.0);
        if heavy {
            weigh(&mut c, &g);
            // (Something heavy in the hand: so many times the weight on the elbow and the shoulder.)
            let more = env("PAYLOAD", 1.0);
            for id in [2u8, 3] {
                sim(&mut c).servo(id).load *= more;
            }
        }
        run(&mut c, TICK_S);
        t += TICK_S;
        let mut line = format!("{t:.2};{doing}");
        for id in 1..=6u8 {
            let s = sim(&mut c).servo(id);
            let word = |r: u8| u16::from_le_bytes([s.regs[r as usize], s.regs[r as usize + 1]]);
            line += &format!(
                ";{};{};{:.2};{:.1};{:.3}",
                word(REG_GOAL_POSITION),
                word(REG_GOAL_VELOCITY),
                s.shaft,
                s.speed,
                s.load
            );
        }
        let k = c.spray_keeps.map(|k| k.2).unwrap_or([1.0; 3]);
        line += &format!(";{:.3};{:.3};{:.3}", k[0], k[1], k[2]);
        let tip = tool_at(&c, &g);
        line += &format!(";{:.5};{:.5};{:.5}", tip.0, tip.1, tip.2);
        writeln!(out, "{line}").unwrap();
    }
    show(&c);
}

/// (For looking into an arm from its own settings: ARM=path/to/arm.json. What the spray asks of
/// each joint over the object, against the travel it has; how far out the arm is stretched; and
/// about how much of what a servo can hold at VOLTS the weight of the bare arm takes.)
#[test]
#[ignore]
fn look_at_an_arm_from_its_settings() {
    use super::spray::{geometry_of, picture, skeleton};
    let Ok(path) = std::env::var("ARM") else {
        return;
    };
    let volts: f32 = std::env::var("VOLTS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4.4);
    let config: ArmConfig = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let (g, notes) = geometry_of(&config).unwrap();
    println!("notes {notes:?}\n{g:?}");
    let rest = config.rest_targets();
    let at_rest = g
        .ids()
        .map(|id| rest.iter().find(|t| t.0 == id).unwrap().1 as f32);
    println!(
        "at rest: angles {:?}, skeleton {:?}",
        g.angles(at_rest),
        skeleton(g.angles(at_rest))
    );
    for i in 0..=28 {
        let near = 0.22 + 0.005 * i as f32;
        let centre = near + 0.06 + 0.025;
        let mut c2 = config.clone();
        c2.spray.placed = true;
        c2.spray.out_cm = centre * 100.0;
        c2.spray.foot_cm = 0.0;
        c2.spray.tall_cm = 40.0;
        match picture(&c2) {
            Ok(p) => println!(
                "centre {:.3}: strokes from {:.3} to {:.3} ({:.1} cm)",
                centre,
                p.board.low,
                p.board.high,
                (p.board.high - p.board.low) * 100.0 + 3.0
            ),
            Err(e) => println!(
                "centre {:.3}: {}",
                centre,
                e.to_string().chars().take(80).collect::<String>()
            ),
        }
    }
    let pic = picture(&config).unwrap();
    println!("board {:?}", pic.board);
    // Masses beyond each joint (kg) and where they sit, from the published model, roughly.
    let stall = 19.5 * volts / 7.4; // kg cm
    for (i, place) in pic.places.iter().enumerate() {
        for (r, road) in place.roads.iter().enumerate() {
            if road.length <= 0.0 {
                continue;
            }
            let mut lo = [f32::MAX; 4];
            let mut hi = [f32::MIN; 4];
            let (mut worst_shoulder, mut worst_elbow, mut most_out) = (0.0f32, 0.0f32, 0.0f32);
            let mut worst_at = [0.0f32; 3];
            let steps = (road.length / 0.002).ceil() as usize;
            for k in 0..=steps {
                let along = road.length * k as f32 / steps as f32;
                let Some(pt) = road.at(along) else { continue };
                let p = place.sheet.point(pt);
                let Some(pose) = g.pose(p) else {
                    println!("  no pose at {p:?}");
                    continue;
                };
                for j in 0..4 {
                    lo[j] = lo[j].min(pose[j]);
                    hi[j] = hi[j].max(pose[j]);
                }
                let s = skeleton(g.angles(pose));
                let out = |k: usize| s[k][0].hypot(s[k][1]);
                // lever arms (m) from the shoulder and from the elbow, horizontally
                let (sh, el, wr, tip) = (out(1), out(2), out(3), out(4));
                let upper = 0.103 * ((sh + el) / 2.0 - sh);
                let lower = 0.104 * ((el + wr) / 2.0 - sh);
                let wrist = 0.079 * (wr + (tip - wr) * 0.2 - sh);
                let grip = 0.099 * (wr + (tip - wr) * 0.45 - sh);
                let shoulder_kgcm = (upper + lower + wrist + grip) * 100.0;
                let elbow_kgcm = (0.104 * ((el + wr) / 2.0 - el)
                    + 0.079 * (wr + (tip - wr) * 0.2 - el)
                    + 0.099 * (wr + (tip - wr) * 0.45 - el))
                    * 100.0;
                if shoulder_kgcm.abs() > worst_shoulder.abs() {
                    worst_shoulder = shoulder_kgcm;
                    worst_at = p;
                }
                if elbow_kgcm.abs() > worst_elbow.abs() {
                    worst_elbow = elbow_kgcm;
                }
                let reach = ((s[3][0] - s[1][0]).powi(2)
                    + (s[3][1] - s[1][1]).powi(2)
                    + (s[3][2] - s[1][2]).powi(2))
                .sqrt();
                most_out = most_out.max(reach / (0.1160 + 0.1350));
            }
            let room = [g.base.room, g.shoulder.room, g.elbow.room, g.wrist.room];
            println!(
                "place {i} road {r}: counts {:?} (room {:?}); stretched to {:.0}% of the arm; the bare arm's weight takes {:.0}% of what the shoulder holds at {volts} V (at {:?}) and {:.0}% of the elbow's; a tool of 100 g more: shoulder {:.0}%",
                (0..4).map(|j| (lo[j].round(), hi[j].round())).collect::<Vec<_>>(),
                room.map(|r| (r.0.round(), r.1.round())),
                most_out * 100.0,
                worst_shoulder / stall * 100.0,
                worst_at,
                worst_elbow / stall * 100.0,
                (worst_shoulder + 0.1 * 35.0) / stall * 100.0,
            );
        }
    }
}

/// One recorded tick of one joint: the goal that went to the servo, where it read, the voltage
/// it read, and the weight on it there as the arm's model has it (the horizontal lever, metres).
#[cfg(test)]
struct Recorded {
    goal: f32,
    read: f32,
    volts: f32,
    lever: f32,
}

/// The four tool joints of a recorded spray (a sessions file), tick by tick, for an arm with
/// these settings.
#[cfg(test)]
fn recorded(path: &str, config: &ArmConfig, from: f32, to: f32) -> [Vec<Recorded>; 4] {
    use super::spray::{geometry_of, skeleton};
    let (g, _) = geometry_of(config).unwrap();
    let text = std::fs::read_to_string(path).unwrap();
    let mut lines = text.lines();
    let head: Vec<&str> = lines.next().unwrap().split(',').collect();
    let col = |name: &str| head.iter().position(|h| *h == name).unwrap();
    let names = ["shoulder_pan", "shoulder_lift", "elbow_flex", "wrist_flex"];
    let cols: Vec<[usize; 3]> = names
        .iter()
        .map(|n| {
            [
                col(&format!("{n}_goal")),
                col(&format!("{n}_read")),
                col(&format!("{n}_volts")),
            ]
        })
        .collect();
    let mut out: [Vec<Recorded>; 4] = Default::default();
    for line in lines {
        // (The one field in quotes has no comma in it.)
        let f: Vec<&str> = line.split(',').collect();
        if f.len() != head.len() {
            continue;
        }
        let t: f32 = f[0].parse().unwrap_or(0.0);
        if t < from || t > to {
            continue;
        }
        let num = |i: usize| f[i].parse::<f32>().ok();
        let reads: Vec<Option<f32>> = cols.iter().map(|c| num(c[1])).collect();
        let [Some(a), Some(b), Some(c), Some(d)] = reads[..] else {
            continue;
        };
        let s = skeleton(g.angles([a, b, c, d]));
        let reach = |k: usize| s[k][0].hypot(s[k][1]);
        let levers = [
            0.0,
            (reach(3) + reach(4)) / 2.0 - reach(1),
            (reach(3) + reach(4)) / 2.0 - reach(2),
            (reach(4) - reach(3)) / 2.0,
        ];
        let senses = [0.0, g.shoulder.sense, g.elbow.sense, g.wrist.sense];
        for j in 0..4 {
            let (Some(goal), Some(volts)) = (num(cols[j][0]), num(cols[j][2])) else {
                continue;
            };
            out[j].push(Recorded {
                goal,
                read: reads[j].unwrap(),
                volts,
                lever: -senses[j] * levers[j],
            });
        }
    }
    out
}

/// A simulated servo set so, given the goals a real one was given tick by tick (and the
/// voltage it read): how far the simulated one is from where the real one read, on the
/// average (root mean square, counts), and the readings themselves.
#[cfg(test)]
fn replayed(ticks: &[Recorded], set: [f32; 5]) -> (f32, Vec<f32>) {
    use crate::bus::Bus;
    let [soft, stiction, friction, damping, weight] = set;
    let mut bus = crate::sim::SimBus::new(&[1]);
    {
        let s = bus.servo(1);
        s.shaft = ticks[0].read;
        s.soft = soft;
        s.stiction = stiction;
        s.friction = friction;
        s.damping = damping;
    }
    bus.write(1, REG_TORQUE_ENABLE, &[1]).unwrap();
    let mut sum = 0.0f64;
    let mut reads = Vec::with_capacity(ticks.len());
    // (The voltage readings jump about by themselves: the middle of five.)
    let volts = |k: usize| {
        let mut near: Vec<f32> = (k.saturating_sub(2)..(k + 3).min(ticks.len()))
            .map(|i| ticks[i].volts)
            .collect();
        near.sort_by(|a, b| a.total_cmp(b));
        near[near.len() / 2]
    };
    for (k, tick) in ticks.iter().enumerate() {
        {
            let s = bus.servo(1);
            s.volts = volts(k);
            s.load = weight * tick.lever;
        }
        bus.write(1, REG_GOAL_POSITION, &word_bytes(tick.goal.round() as u16))
            .unwrap();
        bus.advance(TICK_S);
        let at = bus.servo(1).shaft;
        reads.push(at);
        sum += ((at - tick.read) as f64).powi(2);
    }
    ((sum / ticks.len() as f64).sqrt() as f32, reads)
}

/// (For setting the simulated servo by a real arm's recording: ARM=arm.json REPLAY=spray.csv.
/// Each joint's servo is tried with many settings against the goals the real one was given,
/// and the ones that read most like it are printed.)
#[test]
#[ignore]
fn fit_the_simulated_servo_to_a_recording() {
    let (Ok(arm), Ok(path)) = (std::env::var("ARM"), std::env::var("REPLAY")) else {
        return;
    };
    let env = |k: &str, d: f32| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    let config: ArmConfig = serde_json::from_str(&std::fs::read_to_string(arm).unwrap()).unwrap();
    let joints = recorded(&path, &config, env("FROM", 0.0), env("TO", 1e9));
    let names = ["shoulder_pan", "shoulder_lift", "elbow_flex", "wrist_flex"];
    for (j, ticks) in joints.iter().enumerate() {
        if env("JOINT", j as f32) as usize != j {
            continue;
        }
        let as_it_was = replayed(ticks, [28.0, 0.08, 0.05, 1.8, 0.0]).0;
        let mut best: Vec<(f32, [f32; 5])> = Vec::new();
        for soft in [40.0, 55.0, 70.0, 85.0, 100.0, 120.0] {
            for stiction in [0.04, 0.07, 0.10, 0.14, 0.18, 0.25] {
                for friction in [0.02, 0.04, 0.07, 0.10, 0.15, 0.2] {
                    if friction > stiction {
                        continue;
                    }
                    for damping in [0.3, 0.8, 1.8, 3.0] {
                        for weight in if j == 0 {
                            vec![0.0]
                        } else {
                            vec![-1.2, -0.6, 0.0, 0.3, 0.6, 0.9, 1.2, 1.6, 2.0, 2.6]
                        } {
                            let set = [soft, stiction, friction, damping, weight];
                            best.push((replayed(ticks, set).0, set));
                        }
                    }
                }
            }
        }
        best.sort_by(|a, b| a.0.total_cmp(&b.0));
        if let Ok(out) = std::env::var("REPLAY_OUT") {
            use std::io::Write;
            let (_, reads) = replayed(ticks, best[0].1);
            let mut f = std::fs::File::create(format!("{out}.{j}.csv")).unwrap();
            for (tick, sim) in ticks.iter().zip(&reads) {
                writeln!(
                    f,
                    "{},{},{:.1},{},{:.4}",
                    tick.goal, tick.read, sim, tick.volts, tick.lever
                )
                .unwrap();
            }
        }
        println!(
            "{} ({} ticks): as the simulator was, {as_it_was:.1} counts off on the average; best:",
            names[j],
            ticks.len()
        );
        for (off, set) in best.iter().take(5) {
            println!("   {off:5.1} counts  soft {:5.0}  stiction {:.2}  friction {:.2}  damping {:.1}  weight {:.1}", set[0], set[1], set[2], set[3], set[4]);
        }
    }
}

// -- the arm as it was measured ---------------------------------------------------------------------

/// The simulated arm set to answer as a real SO-101 was recorded to (sessions file of
/// 2026-12-09, the goals it was sent replayed into the simulated servo until the readings
/// matched): servos two and a half times as soft as the simulator had them, far more friction
/// in the gearboxes, less weight on the shoulder than was guessed, and a 5 V supply that gives
/// way by three quarters of a volt for every servo's worth of push drawn from it.
fn measured_arm() -> (Controller, Sender<Command>, Vec<f32>) {
    let (mut c, tx, rest) = ready_to_dance();
    c.config.spray.wide_cm = std::env::var("WIDE_CM")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5.0);
    c.config.spray.tall_cm = 21.0;
    // (CROSS=0: one coat, as it comes since beta.52.)
    if std::env::var("CROSS").is_ok_and(|v| v == "0") {
        c.config.spray.cross = false;
    }
    // What a servo of this arm does was read off its own recording, joint by joint. It pushes
    // with 0.75% of all it has for each count it is from its goal (all of it at 133 counts:
    // the gain it comes with), whatever its speed; and what that push does to it gives the
    // rest.
    //                  soft  stiction friction damping  free   creep
    let set: [[f32; 6]; 6] = [
        [133.0, 0.05, 0.008, 0.03, 3400.0, 0.02],
        [133.0, 0.11, 0.045, 0.03, 4500.0, 0.03],
        [133.0, 0.14, 0.05, 0.03, 4000.0, 0.07],
        [143.0, 0.07, 0.010, 0.03, 3700.0, 0.02],
        [145.0, 0.05, 0.010, 0.03, 3700.0, 0.02],
        [145.0, 0.05, 0.010, 0.03, 3700.0, 0.02],
    ];
    for (i, id) in (1..=6u8).enumerate() {
        let s = sim(&mut c).servo(id);
        [s.soft, s.stiction, s.friction, s.damping, s.free, s.creep] = set[i];
    }
    sim(&mut c).droop = Some((5.11, 0.76));
    run(&mut c, 3.0);
    (c, tx, rest)
}

/// (What the arm's weight asks of the shoulder, the elbow and the wrist, as a share of all a
/// servo has at its rated supply, for each metre the weight is out from the joint.)
const MEASURED_WEIGHS: [f32; 3] = [0.3, 0.65, 0.7];

/// The weight of that arm on its shoulder, elbow and wrist as it stands now (as `weigh`, with
/// the weights the recording gave).
fn weigh_as_measured(c: &mut Controller, g: &super::spray::Geometry) {
    let at = g.ids().map(|id| sim(c).servo(id).reading() as f32);
    let joints = super::spray::skeleton(g.angles(at));
    let out = |k: usize| joints[k][0].hypot(joints[k][1]);
    let levers = [
        (
            g.shoulder,
            (out(3) + out(4)) / 2.0 - out(1),
            MEASURED_WEIGHS[0],
        ),
        (
            g.elbow,
            (out(3) + out(4)) / 2.0 - out(2),
            MEASURED_WEIGHS[1],
        ),
        (g.wrist, (out(4) - out(3)) / 2.0, MEASURED_WEIGHS[2]),
    ];
    for (scale, lever, per_metre) in levers {
        sim(c).servo(scale.id).load = -scale.sense * per_metre * lever;
    }
}

/// What a spray of so many objects on the measured arm is like, object by object.
#[derive(Debug, Clone, Copy, Default)]
struct Sprayed {
    seconds: f32,
    /// The tool from its mark: on the average and at the most (mm).
    off: (f32, f32),
    /// On the strokes up and down: how unevenly the tool goes along them (the spread of how far
    /// it is ahead of or behind its mark, mm), how far it wanders to the side of them, and how
    /// far off the face (spreads, mm).
    along: f32,
    aside: f32,
    out: f32,
    /// On the strokes across: how far it wanders above and below them (spread, mm).
    row_aside: f32,
    /// The share of the time on a road that the mark stood still, waiting for the arm.
    stood: f32,
    /// How long the moves between faces took, and the strokes (seconds).
    moves: f32,
    strokes: f32,
    /// The hardest a joint was jolted (its speed changing within a twentieth of a second).
    jolt: f32,
    /// On the strokes across and the steps down between them: the fastest any joint that lifts
    /// the arm was thrown (°/s). The steps are a centimetre or so: nothing there needs speed.
    thrown: f32,
}

thread_local! {
    /// What the measured arm's settings hold from a run before (see `SprayConfig::kept` and
    /// `learnt`): the next `sprayed_as_measured` begins as a program started again would.
    #[allow(clippy::type_complexity)]
    static FROM_BEFORE: std::cell::RefCell<Option<(crate::arm::SprayConfig, Vec<super::spray::KeptRoad>)>> =
        const { std::cell::RefCell::new(None) };
}

fn sprayed_as_measured(
    speed: usize,
    strokes: usize,
    objects: u32,
    kept: Option<[f32; 2]>,
) -> (Vec<Sprayed>, Controller) {
    use super::spray::{picture, skeleton};
    let (mut c, tx, _rest) = measured_arm();
    if let Some((before, roads)) = FROM_BEFORE.with(|b| b.borrow_mut().take()) {
        c.config.spray.kept = before.kept;
        c.config.spray.learnt = before.learnt;
        c.spray_keeps = before.kept;
        c.roads = roads;
    }
    tx.send(Command::SpraySettings {
        strokes,
        speed,
        coats: objects,
        swap_sides: false,
        swap_updown: false,
        pan_from: -35.5,
        pan_to: 40.0,
        roll_left: 70.8,
        roll_right: -122.9,
        grip_open: 46.0,
    })
    .unwrap();
    // (The arm begins with the shares of its pace that the real one had kept, if any are
    // given: for the strokes up and down, and for the moves.)
    if let Some(k) = kept {
        c.spray_keeps = Some((speed, 4.8, [1.0, k[0], k[1]]));
    }
    tx.send(Command::Spray(true)).unwrap();
    run(&mut c, 0.05);
    let pic = picture(&c.config).unwrap();
    let (g, _) = c.spray_geometry().unwrap();
    let spread = |v: &[f32]| -> f32 {
        if v.is_empty() {
            return 0.0;
        }
        let mean = v.iter().sum::<f32>() / v.len() as f32;
        (v.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / v.len() as f32).sqrt()
    };
    let mut out: Vec<Sprayed> = Vec::new();
    let mut object = 1;
    let mut now = Sprayed::default();
    let (mut offs, mut alongs, mut asides, mut outs, mut rows): (
        Vec<f32>,
        Vec<f32>,
        Vec<f32>,
        Vec<f32>,
        Vec<f32>,
    ) = Default::default();
    let (mut on_road, mut stood) = (0usize, 0usize);
    let mut last_along: Option<(usize, usize, f32)> = None;
    let mut speeds: std::collections::VecDeque<[f32; 4]> = Default::default();
    let mut was = g.ids().map(|id| sim(&mut c).servo(id).shaft);
    let mut dump = std::env::var("DUMP")
        .ok()
        .map(|p| std::fs::File::create(p).unwrap());
    let mut close = |now: &mut Sprayed,
                     offs: &mut Vec<f32>,
                     alongs: &mut Vec<f32>,
                     asides: &mut Vec<f32>,
                     outs: &mut Vec<f32>,
                     rows: &mut Vec<f32>,
                     on_road: &mut usize,
                     stood: &mut usize| {
        now.off = (
            offs.iter().sum::<f32>() / offs.len().max(1) as f32,
            offs.iter().copied().fold(0.0, f32::max),
        );
        now.along = spread(alongs);
        now.aside = spread(asides);
        now.out = spread(outs);
        now.row_aside = spread(rows);
        now.stood = *stood as f32 / (*on_road).max(1) as f32;
        out.push(*now);
        *now = Sprayed::default();
        offs.clear();
        alongs.clear();
        asides.clear();
        outs.clear();
        rows.clear();
        *on_road = 0;
        *stood = 0;
    };
    while let Some(at) = spray_now(&c) {
        assert!(now.seconds < 600.0, "it never ended");
        if at.coat != object {
            close(
                &mut now,
                &mut offs,
                &mut alongs,
                &mut asides,
                &mut outs,
                &mut rows,
                &mut on_road,
                &mut stood,
            );
            object = at.coat;
        }
        let doing = spraying(&c).unwrap_or_default();
        if let (Some(place), Some((road, along))) = (at.place, at.along) {
            let spot = &pic.places[place];
            let mark = spot.sheet.point(spot.roads[road].at(along).unwrap());
            let tip = skeleton(g.angles(g.ids().map(|id| pos(&c, id) as f32)))[4];
            let e: [f32; 3] = std::array::from_fn(|k| (tip[k] - mark[k]) * 1000.0);
            offs.push((e[0] * e[0] + e[1] * e[1] + e[2] * e[2]).sqrt());
            on_road += 1;
            if let Some((p, r, before)) = last_along {
                if p == place && r == road && (along - before).abs() < 2e-5 {
                    stood += 1;
                }
            }
            last_along = Some((place, road, along));
            if doing.contains("up and down") {
                alongs.push(e[2]);
                asides.push(e[1]);
                outs.push(e[0]);
            } else if doing.contains("across") {
                rows.push(e[2]);
            }
            now.strokes += TICK_S;
        } else if doing.contains("getting there")
            || doing.contains("standing clear")
            || doing.contains("rest")
        {
            now.moves += TICK_S;
        }
        weigh_as_measured(&mut c, &g);
        run(&mut c, TICK_S);
        now.seconds += TICK_S;
        if let Some(f) = dump.as_mut() {
            use std::io::Write;
            let (rate, behind) = match &c.program {
                super::Program::Spray(s) => (s.rate_now(), s.behind_now()),
                _ => (0.0, [0.0; 4]),
            };
            let mut line = format!(
                "{}\t{:.2}\t{}\t{:.3}",
                object,
                now.seconds,
                doing.replace('\t', " "),
                rate
            );
            for id in g.ids() {
                let (goal, trim) = c
                    .joints
                    .get(&id)
                    .map(|j| (j.axis.pos, j.trim + j.boost / 0.7))
                    .unwrap_or_default();
                let read = pos(&c, id) as f32;
                let s = sim(&mut c).servo(id);
                line += &format!(
                    "\t{:.1}\t{:.1}\t{:.1}\t{:.2}\t{:.2}",
                    goal,
                    trim,
                    read,
                    s.push_now(),
                    s.volts
                );
            }
            for b in behind {
                line += &format!("\t{b:.2}");
            }
            writeln!(f, "{line}").unwrap();
        }
        let here = g.ids().map(|id| sim(&mut c).servo(id).shaft);
        let speed: [f32; 4] = std::array::from_fn(|k| (here[k] - was[k]) / TICK_S * 360.0 / 4096.0);
        was = here;
        speeds.push_back(speed);
        if speeds.len() > 8 {
            speeds.pop_front();
        }
        if speeds.len() == 8 {
            let mean =
                |from: usize, k: usize| (from..from + 3).map(|i| speeds[i][k]).sum::<f32>() / 3.0;
            for k in 0..4 {
                now.jolt = now.jolt.max((mean(5, k) - mean(0, k)).abs());
            }
            if doing.contains("across") || doing.contains("down a row") {
                for k in 1..4 {
                    now.thrown = now.thrown.max(mean(5, k).abs());
                }
            }
        }
    }
    close(
        &mut now,
        &mut offs,
        &mut alongs,
        &mut asides,
        &mut outs,
        &mut rows,
        &mut on_road,
        &mut stood,
    );
    (out, c)
}

/// (What the measured arm does at this version, printed: SPEED, STROKES, OBJECTS.)
#[test]
#[ignore]
fn print_what_the_measured_arm_does() {
    let env = |k: &str, d: f32| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    // (KEPT=0.437,0.40: as the real arm's settings had them.)
    let kept = std::env::var("KEPT").ok().and_then(|kept| {
        let k: Vec<f32> = kept.split(',').filter_map(|v| v.parse().ok()).collect();
        (k.len() == 2).then(|| [k[0], k[1]])
    });
    let (objects, c) = sprayed_as_measured(
        env("SPEED", 2.0) as usize,
        env("STROKES", 16.0) as usize,
        env("OBJECTS", 3.0) as u32,
        kept,
    );
    for (n, o) in objects.iter().enumerate() {
        println!("object {}: {:.0} s (strokes {:.0}, moves {:.0}); tool {:.1} mm off on the average, {:.1} at the most; up and down: along {:.1}, aside {:.1}, off the face {:.1} mm; across: aside {:.1} mm; mark stood {:.0}% of the time; hardest jolt {:.0}°/s; thrown at {:.0}°/s on the strokes across", n + 1, o.seconds, o.strokes, o.moves, o.off.0, o.off.1, o.along, o.aside, o.out, o.row_aside, o.stood * 100.0, o.jolt, o.thrown);
    }
    println!("keeps {:?}", c.spray_keeps);
    println!("kept for each way {:.0?}", c.spray_bias.map(|b| (b.0, b.1)));
    println!("leads {:.3?}", c.spray_bias.map(|b| b.2));
    // (AGAIN=1: and the first object of a program started again, with what the settings
    // kept of that run; AGAIN=0: the same with nothing learnt kept, as before beta.51.)
    if let Ok(again) = std::env::var("AGAIN") {
        let mut before = c.config.spray.clone();
        assert!(
            before.learnt.is_some(),
            "what was learnt is in the settings"
        );
        let mut roads = c.roads.clone();
        if again == "0" {
            before.learnt = None;
            roads.clear();
        }
        println!("roads kept: {}", roads.len());
        FROM_BEFORE.with(|b| *b.borrow_mut() = Some((before, roads)));
        let (objects, _) = sprayed_as_measured(
            env("SPEED", 2.0) as usize,
            env("STROKES", 16.0) as usize,
            1,
            None,
        );
        let o = &objects[0];
        println!("started again: {:.0} s; tool {:.1} mm off on the average, {:.1} at the most; up and down: along {:.1}, aside {:.1}, off the face {:.1} mm; across: aside {:.1} mm; hardest jolt {:.0}°/s; thrown at {:.0}°/s", o.seconds, o.off.0, o.off.1, o.along, o.aside, o.out, o.row_aside, o.jolt, o.thrown);
    }
    let s = c.shared.lock().unwrap();
    for l in s
        .log
        .iter()
        .filter(|l| l.error || l.text.contains("Steadiness"))
    {
        let from = l.text.find("Steadiness").unwrap_or(0);
        println!(
            "! {}",
            l.text.chars().skip(from).take(200).collect::<String>()
        );
    }
}

#[test]
fn the_arm_as_it_was_measured_goes_as_fast_as_it_can_and_keeps_as_close() {
    // The arm this was written for records itself, and the simulated servo is set joint by
    // joint to what its recordings show: it pushes with 0.75% of all it has for each count it
    // is from its goal; its supply sinks by three quarters of a volt for each servo's worth
    // of push, from 5.1 V; a joint that is barely turning is held up more than one that runs
    // (its elbow, lifting the arm, crept at six degrees a second under two thirds of its push
    // and ran at thirty under half).
    //
    // What the real arm did, by its own recordings (the same panel, sixteen strokes, the fast
    // pace): 111 s an object on beta.41; 104 s on beta.42, kept at 45% of its pace on the
    // strokes up and down by rules that took a moment's hard push and a supply reading 4.0 V
    // for an arm with nothing to spare. Started by chance at 72%, the same arm did those
    // strokes in 20 s where it had taken 33, with the tool 13 mm from its mark at the most
    // where it had been 30: it was slower *and* rougher for being held back. The simulated
    // arm does the same on beta.42: 88 s at 72%, and about 100 held at 45 to 50%.
    //
    // Now: a joint that is asked to move and creeps is set going at once; what is put back
    // goes by what the joints push for a while, not for a moment; and the short strokes, the
    // moves and the gripper are let go faster. From where the real arm's settings stand
    // today the same object took 82 s on beta.44; from the 44% and 40% it was at for two
    // days, under 90 within a few objects, by itself.
    //
    // And then the real arm was switched off after twenty seconds, twice, for shaking. Its
    // recording shows where: on the short strokes across, each done in half a second, where
    // at every step down a row the shoulder's goal was moved by two degrees at once (what is
    // kept for each way a joint goes, changing over, and the push for a joint that stands on
    // top of it) and the shoulder was thrown at 38 to 45°/s to go one centimetre. On those
    // strokes one thing is kept for both ways now and no joint is pushed for standing, and
    // they are given 0.7 s each: the same object takes 88 s, and nothing that lifts the arm
    // goes faster than it is asked there.
    let print = |objects: &[Sprayed]| {
        for (n, o) in objects.iter().enumerate() {
            println!("object {}: {:.0} s (strokes {:.0}, moves {:.0}); tool {:.1} mm off on the average, {:.1} at the most; up and down: along {:.1}, aside {:.1}, off the face {:.1} mm; across: aside {:.1} mm; hardest jolt {:.0}°/s; thrown at {:.0}°/s on the strokes across", n + 1, o.seconds, o.strokes, o.moves, o.off.0, o.off.1, o.along, o.aside, o.out, o.row_aside, o.jolt, o.thrown);
        }
    };
    let steady = |objects: &[Sprayed]| {
        for (n, o) in objects.iter().enumerate() {
            assert!(
                o.off.0 <= 5.6 && o.off.1 <= 23.0,
                "object {}: {:.1} mm off, {:.1} at the most",
                n + 1,
                o.off.0,
                o.off.1
            );
            assert!(
                o.along <= 5.6 && o.aside <= 1.8 && o.out <= 1.6,
                "object {}: the strokes up and down are even and straight: {:.1}, {:.1}, {:.1} mm",
                n + 1,
                o.along,
                o.aside,
                o.out
            );
            assert!(
                o.jolt <= 64.0,
                "object {}: jolted by {:.0}°/s",
                n + 1,
                o.jolt
            );
            assert!(
                o.thrown <= 43.0,
                "object {}: on the strokes across a joint was thrown at {:.0}°/s",
                n + 1,
                o.thrown
            );
        }
    };
    // From where it stands today.
    let (objects, c) = sprayed_as_measured(2, 16, 3, Some([0.688, 0.632]));
    print(&objects);
    steady(&objects);
    assert!(
        objects.iter().all(|o| o.seconds < 92.0),
        "{:.0?}",
        objects.iter().map(|o| o.seconds).collect::<Vec<_>>()
    );
    let (_, _, keeps) = c.spray_keeps.unwrap();
    assert!(
        keeps[0] > 0.97 && keeps[1] >= 0.62 && keeps[2] >= 0.63,
        "{keeps:?}"
    );
    assert!(!said(&c, "cannot get to its place") && !said(&c, "cut out"));
    // And from where it was held.
    let (objects, c) = sprayed_as_measured(2, 16, 5, Some([0.437, 0.40]));
    print(&objects);
    steady(&objects);
    assert!(objects[0].seconds < 108.0 && objects[4].seconds < 96.0);
    assert!(
        objects[4].moves < objects[0].moves - 4.0,
        "the moves are let go faster: {:.0} s, then {:.0} s",
        objects[0].moves,
        objects[4].moves
    );
    let (_, _, keeps) = c.spray_keeps.unwrap();
    assert!(keeps[1] > 0.5 && keeps[2] > 0.65, "{keeps:?}");
    assert!(!said(&c, "cannot get to its place") && !said(&c, "cut out"));
}

#[test]
fn one_wild_reading_of_a_temperature_or_a_voltage_is_not_believed_and_a_real_one_is() {
    // In an hour of spraying the real arm's log filled with warnings that its wrist was at
    // 60 to 70 °C and its gripper once at 150. Its recording shows the wrist at 37 to 39 °C
    // throughout: one reading in a few hundred came back wrong, and was acted on as it came.
    // The supply did the same (2.4 V for a hundredth of a second, on a supply that never went
    // under 3.8), and was said to be sagging 8,300 times.
    let (mut c, _tx, _rest) = ready_to_dance();
    run(&mut c, 0.5);
    let lines = |c: &Controller, what: &str| {
        let s = c.shared.lock().unwrap();
        s.log.iter().filter(|l| l.text.contains(what)).count()
    };
    for _ in 0..20 {
        sim(&mut c).servo(4).regs[REG_PRESENT_TEMPERATURE as usize] = 150;
        sim(&mut c).servo(4).volts = 2.4;
        run(&mut c, TICK_S);
        sim(&mut c).servo(4).regs[REG_PRESENT_TEMPERATURE as usize] = 31;
        sim(&mut c).servo(4).volts = 5.1;
        run(&mut c, 0.2);
    }
    assert_eq!(lines(&c, "°C") + lines(&c, "sagging"), 0);
    let view = c.view(4).unwrap();
    assert_eq!(view.temperature, 31);
    assert!((view.voltage - 5.1).abs() < 0.05, "{}", view.voltage);
    // A servo that really is hot is still named, within a few hundredths of a second.
    sim(&mut c).servo(4).regs[REG_PRESENT_TEMPERATURE as usize] = 64;
    run(&mut c, 0.1);
    assert_eq!(lines(&c, "is at 64 °C"), 1);
    // And a supply that really sinks is said to be sagging: once, however often it does it.
    for _ in 0..40 {
        for id in 1..=6 {
            sim(&mut c).servo(id).volts = 4.0;
        }
        run(&mut c, 0.5);
        for id in 1..=6 {
            sim(&mut c).servo(id).volts = 5.1;
        }
        run(&mut c, 1.0);
    }
    assert_eq!(lines(&c, "sagging"), 1);
}

#[test]
fn a_joint_asked_to_move_that_stands_is_given_more_until_it_goes() {
    let mut u = super::spray::Unstick::default();
    let mut broke = [0.0f32; 2];
    // Asked to go down its scale at 40 degrees a second, 20 counts behind, standing at 2397.
    let given: Vec<f32> = (0..30)
        .map(|_| u.given(-455.0, -20.0, 2397.0, -30.0, &mut broke))
        .collect();
    println!("{given:.1?}");
    assert!(given[1] == 0.0, "not before it has had a moment");
    assert!(
        given[29] < -40.0,
        "more and more, the way it is asked: {given:.1?}"
    );
    // Creeping (a tenth of the speed asked) is not going: it is given more still.
    let mut here = 2397.0;
    let crept: Vec<f32> = (0..6)
        .map(|_| {
            here -= 0.45;
            u.given(-455.0, -20.0, here, -30.0, &mut broke)
        })
        .collect();
    assert!(crept[5] <= given[29], "{crept:.1?}");
    // It goes: what it was given is taken off again, and what it took is remembered.
    let after: Vec<f32> = (0..30)
        .map(|_| {
            here -= 4.0;
            u.given(-455.0, -20.0, here, -30.0, &mut broke)
        })
        .collect();
    assert!(after[29].abs() < 2.0, "{after:.1?}");
    assert!(broke[0] > 20.0 && broke[1] == 0.0, "{broke:?}");
    // The next time most of that is there within a few hundredths of a second.
    let mut u = super::spray::Unstick::default();
    let again: Vec<f32> = (0..12)
        .map(|_| u.given(-455.0, -20.0, 2000.0, -30.0, &mut broke))
        .collect();
    assert!(again[11] < -0.6 * broke[0], "{again:.1?} of {broke:?}");
    // Never more than a servo should be asked for in all.
    let mut u = super::spray::Unstick::default();
    let capped = (0..60)
        .map(|_| u.given(-455.0, -20.0, 2000.0, -100.0, &mut [0.0; 2]))
        .fold(0.0f32, f32::min);
    assert!(capped >= -20.5, "{capped}");
    // It is given up after a while: a joint that has not moved by then is not held by its
    // own gears, and pushing harder is not what it needs.
    let mut u = super::spray::Unstick::default();
    let long: Vec<f32> = (0..120)
        .map(|_| u.given(-455.0, -20.0, 2000.0, -30.0, &mut [0.0; 2]))
        .collect();
    assert!(long[119].abs() < 2.0, "{:.1?}", &long[100..]);
    // And a joint that is not behind, or not asked to move, is given nothing.
    let mut u = super::spray::Unstick::default();
    assert!((0..40).all(|_| u.given(-455.0, 5.0, 2000.0, 0.0, &mut [0.0; 2]) == 0.0));
    assert!((0..40).all(|_| u.given(-10.0, -20.0, 2000.0, 0.0, &mut [0.0; 2]) == 0.0));
}

// -- plugged in and ready -------------------------------------------------------------------

/// An arm that has calibrated itself, at rest.
fn self_calibrated() -> (Controller, Sender<Command>) {
    let (mut c, tx) = uncalibrated(STOPS);
    c.config.auto_calibrate = false;
    tx.send(Command::SelfCalibrate).unwrap();
    run(&mut c, 0.05);
    finish_calibrating(&mut c);
    assert!(c.config.servos.iter().all(|cal| cal.calibrated));
    tx.send(Command::ReleaseAll).unwrap();
    run(&mut c, 0.5);
    c.config.auto_calibrate = true;
    (c, tx)
}

fn finish_calibrating(c: &mut Controller) {
    let mut t = 0.0;
    while matches!(c.program, Program::AutoCal(_)) {
        assert!(t < 400.0, "stuck");
        run(c, 0.1);
        c.touch_keys();
        t += 0.1;
    }
    run(c, 1.0);
}

/// The same arm, plugged into a program that has these settings for it.
fn plugged_into(mut from: Controller, config: ArmConfig) -> (Controller, Sender<Command>) {
    let bus = from.bus.take();
    let (tx, rx) = std::sync::mpsc::channel();
    let mut c = Controller::new(
        Arc::new(Mutex::new(Shared::default())),
        rx,
        tx.clone(),
        config,
        true,
    );
    c.bus = bus;
    c.after_connect();
    (c, tx)
}

/// A motor as it comes out of its box, where this one was.
fn new_motor(c: &mut Controller, id: u8) {
    let s = sim(c).servo(id);
    for (reg, value) in [
        (REG_HOMING_OFFSET, 0u16),
        (REG_MIN_POSITION, 0),
        (REG_MAX_POSITION, POSITION_MAX as u16),
    ] {
        s.regs[reg as usize..reg as usize + 2].copy_from_slice(&word_bytes(value));
    }
}

#[test]
fn an_arm_that_was_calibrated_once_is_ready_on_any_computer_as_it_is_plugged_in() {
    // A calibration is stored in the motors as well as in the settings file. The file stays on
    // the computer the arm was calibrated on; the motors go with the arm. So a computer that
    // has never seen this arm, with no settings at all, reads the calibration out of the motors
    // and has nothing left to ask of anybody.
    let (c, _tx) = self_calibrated();
    let there = c.config.clone();
    let (mut c, _tx) = plugged_into(c, ArmConfig::default());
    let lay: Vec<f32> = (1..=6u8).map(|id| sim(&mut c).servo(id).shaft).collect();
    run(&mut c, 30.0);
    assert!(said(&c, "Calibration read from the arm's own motors"));
    assert_eq!(c.config.servos.len(), 6);
    for (i, id) in (1..=6u8).enumerate() {
        let (here, was) = (
            c.config.find(id).unwrap().clone(),
            there.find(id).unwrap().clone(),
        );
        assert!(here.calibrated, "{} is ready", here.name);
        assert_eq!(here.name, was.name);
        assert_eq!(
            (
                here.zero_offset,
                here.min_counts,
                here.max_counts,
                here.zero_counts
            ),
            (
                was.zero_offset,
                was.min_counts,
                was.max_counts,
                was.zero_counts
            ),
            "{}: the same zero and the same travel as where it was measured",
            here.name
        );
        // Where it lies is its rest: the arm was at rest when it was unplugged.
        assert!(
            (here.rest_counts.unwrap() - was.rest_counts.unwrap()).abs() <= 12,
            "{} rests at {:?}, where it rested at {:?}",
            here.name,
            here.rest_counts,
            was.rest_counts
        );
        // Nothing was measured again, and nothing moved.
        assert!(
            (sim(&mut c).servo(id).shaft - lay[i]).abs() < 2.0,
            "{} was not moved",
            here.name
        );
        assert!(!c.holding(id), "nor taken hold of");
    }
    assert!(c.no_program() && c.plug.waiting.is_empty());
    assert!(c.auto_calibration().is_none());
    // Which way each joint is shown: away from where it rests is up. The shoulder rests on its
    // low end and the elbow on its high one, as an SO-101's do.
    assert!(!c.config.find(2).unwrap().inverted);
    assert!(c.config.find(3).unwrap().inverted);
    // And it is usable as it is: Rest, and a key.
    c.handle(Command::HoldAll).unwrap();
    c.handle(Command::SetSpeed(2)).unwrap();
    c.handle(Command::Jog {
        id: 1,
        direction: 1,
    })
    .unwrap();
    for _ in 0..60 {
        run(&mut c, 0.1);
        c.touch_keys();
    }
    let shaft = sim(&mut c).servo(1).shaft;
    assert!(
        shaft < 3300.0 - 10.0 && shaft > 3300.0 - 60.0,
        "a jog stops at the limit the motor carried: {shaft}"
    );
}

#[test]
fn a_new_motor_is_measured_by_the_arm_itself_after_a_countdown_that_can_be_put_off() {
    let (mut c, _tx) = self_calibrated();
    let there = c.config.clone();
    // The wrist's motor burns out and a new one is put in its place, with the same ID.
    new_motor(&mut c, 4);
    let (mut c, tx) = plugged_into(c, there.clone());
    run(&mut c, 1.1);
    assert!(
        said(&c, "holds no calibration"),
        "the saved one described a motor that is gone"
    );
    assert!(!c.config.find(4).unwrap().calibrated);
    for id in [1u8, 2, 3, 5, 6] {
        assert_eq!(
            c.config.find(id),
            there.find(id),
            "the others are as they were"
        );
    }
    // The window is told what is about to happen, and in how long.
    let told = c.auto_calibration().unwrap();
    assert_eq!(told.names, vec!["wrist_flex".to_string()]);
    assert!(
        told.seconds > 7.0 && told.seconds <= 8.0 && told.held.is_none(),
        "{told:?}"
    );
    run(&mut c, 6.0);
    assert!(c.no_program(), "not before the countdown is over");
    // The stop holds it; with the stop cleared it counts down again from the start.
    tx.send(Command::Estop(true)).unwrap();
    run(&mut c, 20.0);
    assert!(c.no_program());
    assert!(c.auto_calibration().unwrap().held.is_some());
    tx.send(Command::Estop(false)).unwrap();
    run(&mut c, 7.0);
    assert!(c.no_program());
    let lay: Vec<f32> = (1..=6u8).map(|id| sim(&mut c).servo(id).shaft).collect();
    run(&mut c, 2.5);
    assert!(
        matches!(c.program, Program::AutoCal(_)),
        "then it begins by itself"
    );
    let mut furthest = [0.0f32; 6];
    let mut t = 0.0;
    while matches!(c.program, Program::AutoCal(_)) {
        assert!(t < 200.0);
        run(&mut c, 0.1);
        c.touch_keys();
        t += 0.1;
        for (i, id) in (1..=6u8).enumerate() {
            furthest[i] = furthest[i].max((sim(&mut c).servo(id).shaft - lay[i]).abs());
        }
    }
    run(&mut c, 1.0);
    // Only the new one was run to its ends.
    assert!(
        furthest[3] > 800.0,
        "the new motor was measured: {furthest:?}"
    );
    for i in [0usize, 1, 2, 4, 5] {
        assert!(
            furthest[i] < 30.0,
            "joint {} stayed where it was: {furthest:?}",
            i + 1
        );
    }
    let (now, was) = (
        c.config.find(4).unwrap().clone(),
        there.find(4).unwrap().clone(),
    );
    assert!(now.calibrated);
    let offset = sim(&mut c).servo(4).offset();
    assert!(
        (now.min_counts + offset - (was.min_counts + was.zero_offset.unwrap())).abs() <= 8
            && (now.max_counts + offset - (was.max_counts + was.zero_offset.unwrap())).abs() <= 8,
        "and has the travel the joint has: {now:?} for {was:?}"
    );
    assert!(c.auto_calibration().is_none());
    for id in [1u8, 2, 3, 5, 6] {
        assert_eq!(c.config.find(id), there.find(id));
    }

    // Not now: it is left alone, and not offered again while the program runs.
    c.handle(Command::ReleaseAll).unwrap();
    run(&mut c, 0.5);
    new_motor(&mut c, 4);
    let (mut c, tx) = plugged_into(c, there.clone());
    run(&mut c, 2.0);
    assert!(c.auto_calibration().is_some());
    tx.send(Command::AutoCalibrateNotNow).unwrap();
    run(&mut c, 30.0);
    assert!(c.no_program() && !c.config.find(4).unwrap().calibrated);
    assert!(c.auto_calibration().is_none());
    tx.send(Command::Scan).unwrap();
    run(&mut c, 30.0);
    assert!(c.no_program(), "a scan does not bring it back either");

    // And with the setting off nothing is ever started unasked.
    let mut quiet = there.clone();
    quiet.auto_calibrate = false;
    let (mut c, tx) = plugged_into(c, quiet);
    run(&mut c, 30.0);
    assert!(c.no_program() && !c.config.find(4).unwrap().calibrated);
    assert!(c.auto_calibration().is_none());
    // Until it is turned on.
    tx.send(Command::SetAutoCalibrate(true)).unwrap();
    run(&mut c, 9.0);
    assert!(matches!(c.program, Program::AutoCal(_)));
}

#[test]
fn a_motor_on_an_id_the_arm_does_not_have_is_added_as_one_more_joint() {
    let (mut c, tx) = self_calibrated();
    let six = c.config.clone();
    // A seventh motor is plugged into the chain while the program is running.
    let mut seventh = crate::sim::SimServo::new(9, 2100.0);
    seventh.stops = Some((1100.0, 3000.0));
    seventh.volts = 5.1;
    sim(&mut c).servos.push(seventh);
    run(&mut c, 7.0);
    assert!(said(&c, "A motor the arm did not have was found (ID 9"));
    assert_eq!(c.config.servos.len(), 7);
    let new = c.config.find(9).unwrap().clone();
    assert_eq!(new.name, "servo_9");
    assert!(!new.calibrated);
    for id in 1..=6u8 {
        assert_eq!(c.config.find(id), six.find(id));
    }
    // And is measured like any new motor.
    let told = c.auto_calibration().unwrap();
    assert_eq!(told.names, vec!["servo_9".to_string()]);
    run(&mut c, 9.0);
    assert!(matches!(c.program, Program::AutoCal(_)));
    finish_calibrating(&mut c);
    let new = c.config.find(9).unwrap().clone();
    assert!(
        new.calibrated,
        "{:?}",
        c.health.as_ref().map(|h| h.lines.clone())
    );
    let offset = sim(&mut c).servo(9).offset();
    assert!(
        (new.min_counts + offset - 1100).abs() < 40 && (new.max_counts + offset - 3000).abs() < 40,
        "{new:?}"
    );
    // A motor the operator takes off the arm is not put back behind their back.
    let mut config = c.config.clone();
    config.remove_servo(9);
    tx.send(Command::SetConfig(config)).unwrap();
    run(&mut c, 20.0);
    assert_eq!(c.config.servos.len(), 6);
    tx.send(Command::Scan).unwrap();
    run(&mut c, 20.0);
    assert_eq!(c.config.servos.len(), 6);

    // A leader arm on the same bus has motors of its own on it: they are not this arm's joints.
    let (mut c, _tx) = arm(true);
    run(&mut c, 20.0);
    assert_eq!(c.config.servos.len(), 6);
    assert!(c.no_program());
}

#[test]
fn a_joint_calibrated_somewhere_else_since_is_taken_as_its_motor_has_it() {
    let (mut c, _tx) = self_calibrated();
    let there = c.config.clone();
    let was = there.find(2).unwrap().clone();
    // Another computer calibrated the shoulder again and put its zero 100 counts along.
    let offset = was.zero_offset.unwrap() + 100;
    {
        let s = sim(&mut c).servo(2);
        for (reg, value) in [
            (REG_HOMING_OFFSET, encode_offset(offset).unwrap()),
            (REG_MIN_POSITION, (was.min_counts - 100 + 30) as u16),
            (REG_MAX_POSITION, (was.max_counts - 100 - 30) as u16),
        ] {
            s.regs[reg as usize..reg as usize + 2].copy_from_slice(&word_bytes(value));
        }
    }
    let (mut c, _tx) = plugged_into(c, there.clone());
    run(&mut c, 20.0);
    let now = c.config.find(2).unwrap().clone();
    assert!(
        now.calibrated && c.no_program(),
        "nothing is measured for it"
    );
    assert_eq!(now.zero_offset, Some(offset));
    assert_eq!(
        (now.min_counts, now.max_counts),
        (was.min_counts - 70, was.max_counts - 130)
    );
    // Its rest pose is the same place on the arm, read against the zero it has now.
    // (It lies on its low end, which is just outside the travel it may use.)
    let lies = pos(&c, 2).clamp(now.min_counts, now.max_counts);
    assert!(
        (now.rest_counts.unwrap() - lies).abs() <= 12,
        "{:?} for {lies}",
        now.rest_counts
    );
    assert_eq!(
        now.inverted, was.inverted,
        "and the way it is shown is the operator's"
    );
    for id in [1u8, 3, 4, 5, 6] {
        assert_eq!(c.config.find(id), there.find(id));
    }
    // A motor that has the zero that is saved for it, and the whole turn as its travel (an arm
    // calibrated when the travel was kept only in the file): what is saved still holds, and
    // nothing is dropped or measured again.
    let kept = c.config.clone();
    let s = sim(&mut c).servo(3);
    for (reg, value) in [
        (REG_MIN_POSITION, 0u16),
        (REG_MAX_POSITION, POSITION_MAX as u16),
    ] {
        s.regs[reg as usize..reg as usize + 2].copy_from_slice(&word_bytes(value));
    }
    let (mut c, _tx) = plugged_into(c, kept.clone());
    run(&mut c, 20.0);
    assert_eq!(c.config.find(3), kept.find(3));
    assert!(c.no_program() && c.auto_calibration().is_none());
    assert!(!said(&c, "holds no calibration"));
    // What a motor says is asked twice: one wrong reply does not undo a calibration.
    assert_eq!(
        crate::plug::holds(0, 0, POSITION_MAX),
        crate::plug::Holds::Nothing(0)
    );
    assert_eq!(
        crate::plug::holds(-1575, 693, 3404),
        crate::plug::Holds::Calibration(-1575, 693, 3404)
    );
    assert_eq!(
        crate::plug::holds(0, 3000, 2000),
        crate::plug::Holds::Nonsense
    );
    assert_eq!(
        crate::plug::holds(0, 2000, 2050),
        crate::plug::Holds::Nonsense
    );
}

// -- how much is painted, and painting by hand ------------------------------------------------

fn painted(c: &Controller) -> super::spray::Painted {
    match &c.program {
        Program::Spray(s) => s.coverage().painted(),
        _ => panic!("not spraying"),
    }
}

fn by_hand(c: &Controller) -> bool {
    matches!(&c.program, Program::Spray(s) if s.by_hand())
}

/// Let time pass with the window alive (it says so every frame while the spray is on).
fn run_alive(c: &mut Controller, seconds: f32) {
    for _ in 0..(seconds / 0.05).round().max(1.0) as usize {
        c.touch_keys();
        run(c, 0.05);
    }
}

#[test]
fn the_meter_says_how_much_of_each_face_of_the_object_is_painted() {
    let (mut c, tx, _rest) = ready_to_dance();
    spray_briefly(&tx, 6, 2);
    run(&mut c, 0.05);
    assert_eq!(painted(&c).all, 0.0, "nothing yet");
    // Half way down the strokes across the front: part of the front, and it only ever grows.
    spray_until(&mut c, "front  ·  across 3 of 6");
    let mut last = painted(&c).faces[0];
    assert!(last > 0.1 && last < 0.6, "{last}");
    assert_eq!(painted(&c).faces[1..], [0.0; 3]);
    while !spraying(&c).unwrap().contains("left side") {
        run(&mut c, 0.05);
        let now = painted(&c).faces[0];
        assert!(now >= last);
        last = now;
    }
    // The front done as it was planned: all of it, to the last square.
    let p = painted(&c);
    assert!(p.faces[0] >= super::spray::ALL_OVER, "{:?}", p.faces);
    assert_eq!(p.by_hand, 0.0);
    assert!(
        p.all > 0.3 && p.all < 0.6,
        "the front is under half of the whole: {}",
        p.all
    );
    // The whole object, and it is said; the next one starts bare.
    spray_until(&mut c, "object 2");
    assert!(said(&c, "Spray: object 1 is painted all over."));
    assert!(painted(&c).all < 0.05);
    // A face with a pass left out of it is not all painted, and it shows where: the squares
    // about that stroke.
    let strokes: Vec<((f32, f32), (f32, f32))> = (0..5)
        .map(|k| {
            (
                (0.0, 0.11 + 0.02 * k as f32),
                (0.05, 0.11 + 0.02 * k as f32),
            )
        })
        .collect();
    let mut face = super::spray::FaceCover::new(0.05, 0.10, 0.20, &strokes);
    let along = |face: &mut super::spray::FaceCover, s: &((f32, f32), (f32, f32)), how: u8| {
        for k in 0..=50 {
            let t = k as f32 / 50.0;
            face.stamp((s.0 .0 + (s.1 .0 - s.0 .0) * t, s.0 .1), how);
        }
    };
    for (k, s) in strokes.iter().enumerate() {
        if k != 2 {
            along(&mut face, s, super::spray::BY_PROGRAM);
        }
    }
    let (share, by_hand) = face.painted();
    assert!(share > 0.7 && share < 0.95 && by_hand == 0.0, "{share}");
    let bare: Vec<f32> = (0..face.cells.len())
        .filter(|k| face.cells[*k] == 0)
        .map(|k| face.centre(k).1)
        .collect();
    assert!(
        bare.iter().all(|z| (z - 0.15).abs() < 0.011),
        "about the stroke left out"
    );
    // Gone over by hand, it is painted, and it is known to have been by hand.
    along(&mut face, &strokes[2], super::spray::BY_HAND);
    let (share, by_hand) = face.painted();
    assert!(
        share >= super::spray::ALL_OVER && by_hand > 0.05,
        "{share} {by_hand}"
    );
}

#[test]
fn the_tool_is_taken_by_hand_over_the_object_and_given_back_to_the_program() {
    let (mut c, tx, _rest) = ready_to_dance();
    let (g, _) = c.spray_geometry().unwrap();
    spray_briefly(&tx, 4, 1);
    run(&mut c, 0.05);
    // Not while the object is not in front of the arm to be painted.
    assert!(
        c.handle(Command::SprayPaint(Some(true))).is_err(),
        "the program has the paint"
    );
    spray_until(&mut c, "front  ·  across 2 of 4");
    run(&mut c, 0.1);
    let keeps = match &c.program {
        Program::Spray(s) => s.stats().keeps,
        _ => unreachable!(),
    };
    let before = painted(&c);
    c.handle(Command::SprayByHand(true)).unwrap();
    run_alive(&mut c, 0.1);
    assert!(by_hand(&c) && said(&c, "Spray: by hand."));
    assert!(
        spraying(&c).unwrap().starts_with("by hand  ·  front"),
        "{:?}",
        spraying(&c)
    );
    // The arm takes the tool to the middle of the face, the paint shut; then the keys have it.
    let mut t = 0.0;
    while spray_now(&c).unwrap().hand.is_none() {
        assert!(t < 10.0, "{:?}", spraying(&c));
        run_alive(&mut c, 0.05);
        t += 0.05;
    }
    run_alive(&mut c, 0.5);
    let at = spray_now(&c).unwrap();
    assert!(at.by_hand && !at.paint && at.place == Some(0) && at.along.is_none());
    let (x0, y0, z0, _) = tool_at(&c, &g);
    assert!(y0.abs() < 0.006, "at the middle of the face: {y0}");
    // To the right and up, without paint: the tool goes, on the plane it paints from, and
    // nothing is painted.
    tx.send(Command::SprayHand {
        right: 1,
        up: 1,
        slow: false,
    })
    .unwrap();
    run_alive(&mut c, 0.3);
    tx.send(Command::SprayHand {
        right: 0,
        up: 0,
        slow: false,
    })
    .unwrap();
    run_alive(&mut c, 0.6);
    let (x1, y1, z1, _) = tool_at(&c, &g);
    assert!(
        y1 < y0 - 0.008 && z1 > z0 + 0.008,
        "{y0} {z0} then {y1} {z1}"
    );
    assert!(
        (x1 - x0).abs() < 0.006,
        "it stays on its plane: {x0} then {x1}"
    );
    assert_eq!(painted(&c), before, "no paint, nothing painted");
    // The paint opened (the gripper), and the tool taken down the face: painted, by hand.
    tx.send(Command::SprayPaint(None)).unwrap();
    run_alive(&mut c, 1.5);
    assert!(spray_now(&c).unwrap().paint, "{:?}", spraying(&c));
    assert!(spraying(&c).unwrap().ends_with("paint on"));
    tx.send(Command::SprayHand {
        right: 0,
        up: -1,
        slow: false,
    })
    .unwrap();
    run_alive(&mut c, 2.0);
    tx.send(Command::SprayHand {
        right: 0,
        up: 0,
        slow: false,
    })
    .unwrap();
    run_alive(&mut c, 0.3);
    let now = painted(&c);
    assert!(
        now.faces[0] > before.faces[0] + 0.05 && now.by_hand > 0.02,
        "{before:?} then {now:?}"
    );
    // Held against the edge it stops at the edge: the tool never leaves the face.
    tx.send(Command::SprayHand {
        right: 1,
        up: 0,
        slow: false,
    })
    .unwrap();
    run_alive(&mut c, 4.0);
    let (_, y, _, _) = tool_at(&c, &g);
    let wide = match &c.program {
        Program::Spray(s) => s.coverage().faces[0].across,
        _ => unreachable!(),
    };
    assert!(y > -wide / 2.0 - 0.006, "{y} on a face {wide} wide");
    let held = spray_now(&c).unwrap().hand.unwrap();
    assert!((held.0 - wide).abs() < 1e-4);
    // A window that stops saying the key is held: the tool stops.
    let (_, y_then, _, _) = tool_at(&c, &g);
    tx.send(Command::SprayHand {
        right: -1,
        up: 0,
        slow: false,
    })
    .unwrap();
    run(&mut c, 2.0);
    let (_, y_later, _, _) = tool_at(&c, &g);
    assert!((y_later - y_then).abs() < 0.02, "{y_then} then {y_later}");
    // The stop holds it as it holds everything, and Enter gives it back as it was: by hand.
    tx.send(Command::Estop(true)).unwrap();
    run(&mut c, 0.5);
    assert!(c.spray_stopped.is_some());
    assert!(c.handle(Command::SprayByHand(true)).is_err());
    tx.send(Command::Estop(false)).unwrap();
    run_alive(&mut c, 1.0);
    assert!(
        by_hand(&c) && !spray_now(&c).unwrap().paint,
        "the paint is shut after a stop"
    );
    // The object turned to bring its left side round: the arm stands clear, it turns, and
    // the arm comes to the face that is towards it now.
    tx.send(Command::SprayPaint(Some(true))).unwrap();
    run_alive(&mut c, 1.5);
    assert!(spray_now(&c).unwrap().paint);
    tx.send(Command::SprayHandTurn).unwrap();
    run_alive(&mut c, 0.05);
    let mut t = 0.0;
    let mut turned = false;
    while !(spray_now(&c).unwrap().place == Some(1) && spray_now(&c).unwrap().hand.is_some()) {
        assert!(t < 30.0, "{:?}", spraying(&c));
        let at = spray_now(&c).unwrap();
        turned |= at.facing > 0.2 && at.facing < 0.8;
        assert!(!at.paint, "nothing is sprayed while it turns");
        run_alive(&mut c, 0.05);
        t += 0.05;
    }
    assert!(turned && spray_now(&c).unwrap().facing == 1.0);
    // The paint that was shut for the turn stays shut until it is opened again.
    run_alive(&mut c, 2.0);
    assert!(!spray_now(&c).unwrap().paint);
    assert_eq!(
        painted(&c).faces[1],
        0.0,
        "nothing on the side it has come to"
    );
    // Given back: the object goes round to where the program had it, and the program takes up
    // at the stroke it was on, at the pace it had.
    c.handle(Command::SprayByHand(false)).unwrap();
    let mut t = 0.0;
    while by_hand(&c) {
        assert!(t < 60.0, "{:?}", spraying(&c));
        run_alive(&mut c, 0.05);
        t += 0.05;
    }
    assert!(said(&c, "by hand is off"));
    let at = spray_now(&c).unwrap();
    assert!(!at.by_hand && at.facing == 0.0, "{at:?}");
    let doing = spraying(&c).unwrap();
    assert!(doing.starts_with("front"), "{doing}");
    let seen = spray_out(&mut c);
    assert!(
        seen.iter().any(|s| s == "front  ·  across 2 of 4"),
        "{seen:?}"
    );
    assert!(
        seen.iter().any(|s| s.contains("right side")),
        "and the rest of the object"
    );
    assert_eq!(
        c.spray_keeps.unwrap().2,
        keeps,
        "being taken by hand is not the arm falling behind"
    );
    assert!(said(&c, "Spray done"));
    // While the object turns there is no face to paint.
    spray_briefly(&tx, 4, 1);
    run(&mut c, 0.05);
    spray_until(&mut c, "the object is turning");
    run(&mut c, 0.3);
    assert!(c.handle(Command::SprayByHand(true)).is_err());
    assert!(!by_hand(&c));
}

// -- beta.46: steadiness, touching up, the film, the turntable, IDs by itself ------------------

#[test]
fn steadiness_is_how_far_the_joints_speed_is_from_what_they_are_asked() {
    use super::spray::{Meter, ROUGH_SHAKING, ROUGH_STEADY};
    // A joint asked to go at 20°/s that goes at 20°/s, a tick behind: steady.
    let step = counts(20.0) * TICK_S;
    let mut smooth = Meter::default();
    // The same joint standing for six ticks and then thrown forward to catch up, over and
    // over: what the arm did on the strokes across when it was switched off for shaking.
    let mut thrown = Meter::default();
    let mut read = 0.0f32;
    for k in 0..400 {
        let set = [0.0, k as f32 * step, 0.0, 0.0];
        smooth.note(
            0,
            0,
            0.001,
            set,
            [0.0, (k as f32 - 1.0) * step, 0.0, 0.0],
            set,
        );
        if k % 12 >= 6 {
            read += 2.0 * step;
        }
        thrown.note(0, 0, 0.001, set, [0.0, read, 0.0, 0.0], set);
    }
    assert!(smooth.roughness()[0] < 1.0, "{:?}", smooth.roughness());
    assert!(smooth.roughness()[0] < ROUGH_STEADY);
    assert!(
        thrown.roughness()[0] >= ROUGH_SHAKING,
        "{:?}",
        thrown.roughness()
    );
    assert_eq!(
        thrown.roughness()[1],
        0.0,
        "nothing was noted of the other kind of stroke"
    );
    // The arm as it was measured, on this version: steady on the strokes across, and it says so.
    let (_, c) = sprayed_as_measured(2, 16, 2, Some([0.688, 0.632]));
    assert!(
        said(&c, "on the strokes across (steady)") || said(&c, "on the strokes across (rough)")
    );
    assert!(!said(&c, "read as shaking"));
    assert_eq!(c.spray_steadied, 1.0);
    assert_eq!(c.production.objects, 2);
    assert_eq!(c.production.all_over, 2, "both painted all over");
    assert!(c.production.seconds > 150.0 && c.production.seconds < 200.0);
}

#[test]
fn what_is_left_bare_on_a_face_is_gone_over_by_the_arm_itself_before_it_leaves() {
    let (mut c, tx, _rest) = ready_to_dance();
    spray_briefly(&tx, 6, 1);
    run(&mut c, 0.05);
    // The front has had all its strokes; a band of it was left bare (as a pass that had to
    // be left out leaves it).
    spray_until(&mut c, "front  ·  closing the gripper");
    let (low, high) = match &mut c.program {
        Program::Spray(s) => {
            let f = &s.coverage().faces[0];
            let (low, high) = (f.low, f.high);
            let middle = (low + high) / 2.0;
            s.wipe(0, middle - 0.012, middle + 0.012);
            (low, high)
        }
        _ => unreachable!(),
    };
    let bare = painted(&c).faces[0];
    assert!(bare < 0.95 && bare > 0.7, "{bare}");
    let seen = spray_until(&mut c, "standing clear");
    assert!(
        seen.iter()
            .any(|s| s.contains("front  ·  touching up 1 of")),
        "{seen:?}"
    );
    assert!(seen
        .iter()
        .any(|s| s.contains("touching up  ·  opening the gripper")));
    assert!(said(&c, "the arm goes over what is bare"));
    let p = painted(&c);
    assert!(p.faces[0] >= super::spray::ALL_OVER, "{:?}", p.faces);
    assert_eq!(p.by_hand, 0.0, "the arm did it, not a person");
    // A narrow side is gone over up and down.
    spray_until(&mut c, "left side  ·  closing the gripper");
    if let Program::Spray(s) = &mut c.program {
        s.wipe(1, low + 0.03, low + 0.06);
    }
    assert!(painted(&c).faces[1] < 0.95);
    let seen = spray_until(&mut c, "standing clear");
    assert!(
        seen.iter()
            .any(|s| s.contains("left side  ·  touching up 1 of 1")),
        "{seen:?}"
    );
    assert!(painted(&c).faces[1] >= super::spray::ALL_OVER);
    // Once for each face of each object, and not at all with the switch off.
    tx.send(Command::SprayTouchUp(false)).unwrap();
    spray_until(&mut c, "back  ·  closing the gripper");
    if let Program::Spray(s) = &mut c.program {
        s.wipe(2, high - 0.05, high - 0.03);
    }
    let seen = spray_out(&mut c);
    assert!(
        !seen.iter().any(|s| s.contains("back  ·  touching up")),
        "{seen:?}"
    );
    assert!(
        said(&c, "Spray: object 1 is")
            && said(&c, "By hand, on the Spray tab, is for what is left")
    );
    // The film: the spray stands longest where the tool turns, so some of the coat is heavy.
    spray_briefly(&tx, 6, 1);
    run(&mut c, 0.05);
    spray_until(&mut c, "left side");
    let p = painted(&c);
    assert!(
        p.thin >= 0.0 && p.heavy >= 0.0 && p.thin + p.heavy < 0.6,
        "{p:?}"
    );
    match &c.program {
        Program::Spray(s) => {
            let f = &s.coverage().faces[0];
            assert!(
                f.film.iter().all(|x| *x > 0),
                "every square of the front has film on it"
            );
            let (least, most) = (f.film.iter().min().unwrap(), f.film.iter().max().unwrap());
            assert!(
                most > least,
                "and not the same everywhere: {least} to {most}"
            );
        }
        _ => unreachable!(),
    }
}

#[test]
fn a_motor_for_the_object_turns_it_and_a_new_motor_is_numbered_by_the_arm() {
    // An arm that keeps ID 1 free: its joints are 2 to 7.
    let (mut c, tx) = self_calibrated();
    assert!(
        c.handle(Command::FreeIdOne).is_ok(),
        "{:?}",
        c.shared.lock().unwrap().log.back()
    );
    run(&mut c, 1.0);
    assert!(c.config.find(1).is_none());
    assert_eq!(c.config.servos[0].id, 7, "the base has the next free ID");
    assert_eq!(c.config.servos[0].name, "shoulder_pan");
    assert!(c.config.servos[0].calibrated, "and everything else it had");
    assert_eq!(sim(&mut c).servo(7).id, 7);
    assert!(said(&c, "ID 1 is free"));
    assert!(c.handle(Command::FreeIdOne).is_err(), "it is free already");
    // A new motor, as it is sold, plugged into the chain: numbered, added, measured.
    let mut new = crate::sim::SimServo::new(1, 2100.0);
    new.volts = 5.1;
    sim(&mut c).servos.push(new);
    run(&mut c, 7.0);
    assert!(
        said(&c, "A new motor (ID 1, as they are sold) was given ID 8"),
        "{:?}",
        c.config.ids()
    );
    assert_eq!(c.config.servos.len(), 7);
    assert_eq!(sim(&mut c).servo(8).id, 8);
    run(&mut c, 9.0);
    assert!(matches!(c.program, Program::AutoCal(_)));
    finish_calibrating(&mut c);
    let table = c.config.find(8).unwrap().clone();
    assert!(
        table.calibrated,
        "{:?}",
        c.health.as_ref().map(|h| h.lines.clone())
    );
    // It is the turntable: a joint of its own, beyond the arm's six.
    assert!(
        c.handle(Command::SprayTurntable(Some(2))).is_err(),
        "not one of the arm's own"
    );
    c.handle(Command::SprayTurntable(Some(8))).unwrap();
    // Where it rests is where the object's front is towards the arm: at the low end of its
    // travel, with three quarters of a turn above it.
    let low = table.min_counts + 40;
    c.config.find_mut(8).unwrap().rest_counts = Some(low);
    c.handle(Command::GoRest).unwrap();
    run(&mut c, 6.0);
    spray_briefly(&tx, 4, 1);
    run(&mut c, 3.0);
    let front = sim(&mut c).servo(8).shaft;
    spray_until(&mut c, "left side  ·  getting there");
    run(&mut c, 0.5);
    let side = sim(&mut c).servo(8).shaft;
    assert!(
        ((side - front).abs() - 1024.0).abs() < 30.0,
        "a quarter of a turn with the object: {front} then {side}"
    );
    spray_until(&mut c, "right side  ·  getting there");
    run(&mut c, 0.5);
    let last = sim(&mut c).servo(8).shaft;
    assert!(
        ((last - front).abs() - 3072.0).abs() < 40.0,
        "{front} then {last}"
    );
    spray_out(&mut c);
    run(&mut c, 1.0);
    assert!(
        (sim(&mut c).servo(8).shaft - front).abs() < 30.0,
        "and back to where the front is towards the arm"
    );
}

// -- beta.47: any computer, a long cable ------------------------------------------------------

#[test]
fn a_power_dip_is_told_from_a_bad_cable_and_a_slow_window_from_a_frozen_one() {
    let (mut c, tx, _rest) = ready_to_dance();
    let lines = |c: &Controller, what: &str| {
        let s = c.shared.lock().unwrap();
        s.log.iter().filter(|l| l.text.contains(what)).count()
    };
    // Asked to connect when it is connected already (the window asks as it opens, and the
    // board may have been found by then): the port is not dropped and opened again.
    assert_eq!(lines(&c, "Connected to the simulated arm"), 1);
    tx.send(Command::Connect { port: None }).unwrap();
    run(&mut c, 0.5);
    assert_eq!(lines(&c, "Connected to the simulated arm"), 1);
    assert!((1..=6u8).all(|id| c.view(id).is_some()));
    // The servo power sinks under load, and every motor goes silent in the same instant: as
    // the real arm did twice in four minutes, 5 m of lead from its supply. It is said to be
    // the power, and not the USB cable.
    c.supply_rest = 5.1;
    // (Silenced here by giving them other IDs, which are not to be taken for new motors.)
    c.config.left_out.extend(101..=106u8);
    for id in 1..=6u8 {
        sim(&mut c).servo(id).volts = 4.0;
    }
    run(&mut c, 0.5);
    for id in 1..=6u8 {
        sim(&mut c).servo(id).id = 100 + id;
    }
    run(&mut c, 1.0);
    assert!(said(&c, "their supply had just read 4.0 V"), "{:?}", c.link);
    assert!(said(&c, "not the USB cable"));
    assert_eq!((c.link.power_dips, c.link.silences), (1, 0));
    for id in 1..=6u8 {
        let s = sim(&mut c).servo(100 + id);
        s.id = id;
        s.volts = 5.1;
    }
    run(&mut c, 15.0);
    assert!((1..=6u8).all(|id| c.view(id).is_some()), "they are back");
    // The same with the power steady: that is the data lead.
    for id in 1..=6u8 {
        sim(&mut c).servo(id).id = 100 + id;
    }
    run(&mut c, 1.0);
    assert!(
        said(&c, "with their supply steady at 5.1 V"),
        "{:?}",
        c.link
    );
    assert_eq!((c.link.power_dips, c.link.silences), (1, 1));
    assert!(c.link.supply_low < 4.1 && c.link.supply_low > 3.9);
    // A window on a slow computer cannot say it is alive as often as one on a fast one: it is
    // given three of its own frames before a held key is let go, and never more than a second
    // and a half, so a window that has really frozen still lets go.
    assert_eq!(c.watchdog_s(), KEYS_WATCHDOG_S);
    c.handle(Command::WindowPace(0.02)).unwrap();
    assert_eq!(c.watchdog_s(), KEYS_WATCHDOG_S);
    c.handle(Command::WindowPace(0.25)).unwrap();
    assert!((c.watchdog_s() - 0.75).abs() < 1e-6);
    c.handle(Command::WindowPace(9.0)).unwrap();
    assert_eq!(c.watchdog_s(), 1.5);
}

// -- what the arm learns is kept ----------------------------------------------------------------

#[test]
fn what_the_arm_learnt_of_its_roads_is_there_at_the_next_spray_and_only_on_the_same_roads() {
    let said = |c: &Controller, what: &str| {
        c.shared
            .lock()
            .unwrap()
            .log
            .iter()
            .filter(|l| l.text.contains(what))
            .count()
    };
    let (mut c, tx, _rest) = ready_to_dance();
    // One object: every road of it is run once, and learnt from.
    spray_briefly(&tx, 6, 1);
    run(&mut c, 0.05);
    assert_eq!(
        said(&c, "from before"),
        0,
        "nothing is known the first time"
    );
    spray_out(&mut c);
    // Six roads: across and up and down at the front and at the back, up and down at the sides.
    assert_eq!(
        c.roads.len(),
        6,
        "{:?}",
        c.roads
            .iter()
            .map(|r| (r.face, r.upright))
            .collect::<Vec<_>>()
    );
    assert!(c
        .roads
        .iter()
        .all(|r| r.add.iter().flatten().all(|v| v.is_finite())));
    assert!(
        c.roads
            .iter()
            .any(|r| r.add.iter().flatten().any(|v| v.abs() > 0.5)),
        "something was learnt"
    );
    // And what it learnt of its joints is in the settings, for the next day.
    let learnt = c.config.spray.learnt.expect("kept in the settings");
    assert_eq!(
        (learnt.speed, learnt.wide_cm, learnt.tall_cm),
        (2, 9.0, 18.0)
    );
    // The same object again: the arm begins with all six.
    let roads = c.roads.clone();
    spray_briefly(&tx, 6, 1);
    run(&mut c, 0.05);
    assert_eq!(said(&c, "knows 6 of these roads from before"), 1);
    tx.send(Command::Spray(false)).unwrap();
    run(&mut c, 3.0);
    // More strokes are other roads: what was learnt of the six is not used on them, and the
    // six are still there for the day the object is painted with six again.
    spray_briefly(&tx, 8, 1);
    run(&mut c, 0.05);
    // (All but the thin sides, that is, which get the same two strokes whatever the number.)
    assert_eq!(said(&c, "knows 2 of these roads from before"), 1);
    assert_eq!(said(&c, "from before"), 2);
    tx.send(Command::Spray(false)).unwrap();
    run(&mut c, 3.0);
    assert!(roads.iter().all(|r| c.roads.contains(r)));
    // A joint calibrated anew is another scale: what was learnt in counts of the old one is
    // not used on it.
    if let Some(cal) = c.config.servos.iter_mut().find(|s| s.id == 2) {
        cal.zero_counts += 40;
    }
    spray_briefly(&tx, 6, 1);
    run(&mut c, 0.05);
    assert_eq!(said(&c, "from before"), 2, "not on a joint calibrated anew");
    tx.send(Command::Spray(false)).unwrap();
    run(&mut c, 3.0);
    // And a file of them that was damaged does no harm: a road with nonsense in it is left.
    let (mut c, tx, _rest) = ready_to_dance();
    c.roads = roads
        .iter()
        .cloned()
        .map(|mut r| {
            r.add[3][1] = f32::NAN;
            r
        })
        .collect();
    spray_briefly(&tx, 6, 1);
    run(&mut c, 0.05);
    assert_eq!(said(&c, "from before"), 0);
    assert!(spraying(&c).is_some());
    tx.send(Command::Spray(false)).unwrap();
    run(&mut c, 3.0);
    // And it can be told to forget (after the arm has been worked on): all of it goes, from
    // the settings too, and the next spray begins as the first did.
    c.roads = roads;
    c.config.spray.learnt = Some(learnt);
    tx.send(Command::SprayForget).unwrap();
    run(&mut c, 0.05);
    assert!(c.roads.is_empty() && c.config.spray.learnt.is_none() && c.spray_bias.is_none());
    spray_briefly(&tx, 6, 1);
    run(&mut c, 0.05);
    assert_eq!(said(&c, "from before"), 0);
}

// -- one coat, and the arm's twin ---------------------------------------------------------------

/// The object as it comes since beta.52 on the arm as it was measured: one coat, three strokes.
fn as_it_comes(c: &Controller) -> ArmConfig {
    let mut config = c.config.clone();
    config.spray.cross = false;
    config.spray.strokes = 3;
    config.spray.speed = 2;
    (
        config.spray.wide_cm,
        config.spray.tall_cm,
        config.spray.thick_cm,
    ) = (12.0, 21.0, 1.2);
    config
}

#[test]
fn the_arms_twin_says_what_an_object_takes_before_it_is_painted() {
    let (c, _tx, _rest) = ready_to_dance();
    let config = as_it_comes(&c);
    let told = super::spray::forecast(config.clone(), true, 5.11);
    println!("{told:?}");
    assert!(told.failed.is_none(), "{:?}", told.failed);
    assert_eq!(told.stamp, super::spray::forecast_stamp(&config));
    // Every face in under five seconds, all of it painted, the tool as near its mark as ever.
    for (face, seconds) in told.faces.iter().enumerate() {
        assert!((1.0..5.0).contains(seconds), "face {face}: {seconds:.1} s");
        assert!(
            told.painted[face] >= ALL_OVER,
            "face {face}: {:.3}",
            told.painted[face]
        );
    }
    assert!(told.all >= ALL_OVER);
    assert!(told.seconds < 60.0, "{:.0} s", told.seconds);
    assert!(told.off_mm < 7.0, "{:.1} mm", told.off_mm);
    assert!(
        told.volts_low < 5.0 && told.volts_low > 3.4,
        "{:.2} V",
        told.volts_low
    );
    // The same object in two coats, crossed, takes half as long again and more.
    let mut crossed = config.clone();
    crossed.spray.cross = true;
    crossed.spray.strokes = 8;
    let slow = super::spray::forecast(crossed.clone(), true, 5.11);
    println!("{slow:?}");
    assert!(slow.failed.is_none(), "{:?}", slow.failed);
    assert!(slow.seconds > told.seconds * 1.4);
    assert_ne!(slow.stamp, told.stamp);
    // Nothing of the arm's own was touched, and nothing was written.
    assert!(!crate::arm::dry());
    assert_eq!(c.config.spray.kept, None);
    // An object the arm cannot paint is said to be so, with the reason.
    let mut far = config.clone();
    far.spray.placed = true;
    far.spray.out_cm = 49.0;
    far.spray.foot_cm = 30.0;
    let none = super::spray::forecast(far, true, 5.11);
    assert!(none.failed.is_some());
}

#[test]
fn one_coat_is_a_few_sweeps_from_further_off_with_the_gripper_opened_on_the_way() {
    use super::spray::standoff_of;
    let (mut c, tx, _rest) = ready_to_dance();
    c.config = as_it_comes(&c);
    // Three strokes over 21 cm are three bands of 7 cm, a stroke along the middle of each:
    // the tool is held 18 cm off, where a spray of fifteen degrees either way reaches 4.8 cm,
    // of which 3.5 is counted on. Two coats, crossed, are painted from 6.
    assert!((standoff_of(&c.config.spray) - 0.18).abs() < 2e-3);
    let mut crossed = c.config.spray.clone();
    crossed.cross = true;
    assert_eq!(standoff_of(&crossed), 0.06);
    // (Eight strokes are painted from nearly as near as ever: near enough for the spray to
    // reach the top and the bottom of the face from the first stroke and the last.)
    let mut many = c.config.spray.clone();
    many.strokes = 8;
    assert!((standoff_of(&many) - 0.0777).abs() < 1e-3);
    let shut = pos(&c, 6);
    spray_briefly(&tx, 3, 1);
    run(&mut c, 0.05);
    assert!((board_of(&c).standoff - 0.18).abs() < 2e-3);
    // The gripper is open as the tool gets to the first stroke: it opened on the way.
    let mut seen = spray_until(&mut c, "across 1 of 3");
    let open = pos(&c, 6);
    assert!(
        (open - shut).abs() as f32 > degrees_as_counts(35.0) as f32,
        "the gripper is open: {shut} to {open}"
    );
    // And shut again by the time the arm stands clear and the object turns.
    seen.extend(spray_until(&mut c, "is turning"));
    assert!(
        ((pos(&c, 6) - shut).abs() as f32) < degrees_as_counts(5.0) as f32,
        "the gripper is shut: {} for {shut}",
        pos(&c, 6)
    );
    seen.extend(spray_out(&mut c));
    // No leg of it is the arm standing while the gripper moves; a wide face has its strokes
    // across and none up and down; a thin side has one stroke down its middle.
    assert!(!seen.iter().any(|s| s.contains("the gripper")), "{seen:?}");
    for face in ["front", "back"] {
        assert!(seen
            .iter()
            .any(|s| s.contains(face) && s.contains("across 3 of 3")));
        assert!(!seen
            .iter()
            .any(|s| s.contains(face) && s.contains("up and down")));
    }
    for face in ["left side", "right side"] {
        assert!(seen
            .iter()
            .any(|s| s.contains(face) && s.contains("up and down 1 of 1")));
    }
    // And all of the object is painted.
    assert_eq!((c.production.objects, c.production.all_over), (1, 1));
    assert!(c.production.last_s > 10.0);
}

#[test]
fn one_coat_reaches_every_corner_of_every_face_whatever_the_object_and_the_strokes() {
    use super::spray::{layout, painted_as_planned, reach_at, SPRAY_COUNTED, STANDOFF_MOST_M};
    // A property of the pattern itself, with the arm out of it: an arm that is on its mark
    // all the way paints every square of every face, the four corners of each included, for
    // any object and any number of strokes, as long as the spray can be made wide enough for
    // that many strokes (the tool is never held more than 18 cm off). And where it cannot,
    // the meter says so: it never reads 100% for a face with a bare strip.
    let (c, _tx, _rest) = ready_to_dance();
    let (g, _) = c.spray_geometry().unwrap();
    let (mut covered, mut short) = (0, 0);
    for wide in [3.0, 5.0, 9.0, 12.0, 16.0] {
        for tall in [6.0, 12.0, 18.0, 21.0] {
            for thick in [0.5, 1.2, 2.5, 5.0, 8.0] {
                for strokes in 1..=16usize {
                    let mut area = c.config.spray.clone();
                    area.cross = false;
                    area.strokes = strokes;
                    (area.wide_cm, area.tall_cm, area.thick_cm) = (wide, tall, thick);
                    let Ok(laid) = layout(&g, &area) else {
                        continue;
                    };
                    let what = format!("{wide} x {tall} x {thick} cm, {strokes} strokes");
                    let cover = painted_as_planned(&laid);
                    let height = laid.board.top() - laid.board.bottom();
                    let wide_enough = height / (2.0 * strokes as f32) / SPRAY_COUNTED
                        <= reach_at(STANDOFF_MOST_M) + 1e-4;
                    let painted = cover.painted();
                    if !wide_enough {
                        // (Too few strokes for the spray, from as far off as it is ever held,
                        // to count on meeting. Where it cannot meet at all, the meter must
                        // say so.)
                        if height / (2.0 * strokes as f32) > reach_at(STANDOFF_MOST_M) + 0.004 {
                            assert!(painted.all < 1.0, "{what}: {:?}", painted.faces);
                            short += 1;
                        }
                        continue;
                    }
                    for (k, face) in cover.faces.iter().enumerate() {
                        let bare = face.cells.iter().filter(|c| **c == 0).count();
                        assert_eq!(bare, 0, "{what}: face {k} has {bare} bare squares");
                        for corner in [
                            0,
                            face.nu - 1,
                            face.cells.len() - face.nu,
                            face.cells.len() - 1,
                        ] {
                            assert_ne!(face.cells[corner], 0, "{what}: a corner of face {k}");
                        }
                    }
                    covered += 1;
                }
            }
        }
    }
    assert!(
        covered > 500 && short > 20,
        "{covered} covered, {short} short"
    );
}

/// When each joint's card changed between Moving and Holding (seconds from the start).
fn card_changes(c: &mut Controller, seconds: f32) -> Vec<Vec<f32>> {
    let mut was: Vec<bool> = (1..=6u8)
        .map(|id| c.views.iter().find(|v| v.id == id).unwrap().active)
        .collect();
    let mut changes = vec![Vec::new(); 6];
    for i in 0..(seconds / TICK_S).round() as usize {
        run(c, TICK_S);
        if i % 5 == 0 {
            c.touch_keys();
        }
        for (k, id) in (1..=6u8).enumerate() {
            let v = c.views.iter().find(|v| v.id == id).unwrap();
            if v.active != was[k] {
                changes[k].push(i as f32 * TICK_S);
            }
            was[k] = v.active;
        }
    }
    changes
}

/// No word on a card is shown for less than `MOVING_HOLD_S`: anything shorter is a blink.
fn no_blink(changes: &[Vec<f32>]) -> bool {
    changes
        .iter()
        .all(|at| at.windows(2).all(|w| w[1] - w[0] >= MOVING_HOLD_S as f32 - 1e-3))
}

#[test]
fn a_joint_card_says_moving_while_the_arm_dances_or_sprays_and_does_not_blink() {
    // (The servo's own moving flag, which the cards went by until 1.0.0-beta.54, changed 15 to 43
    // times in the ten seconds of this dance, and up to 63 times in the twenty of this spray: a
    // card blinking between Moving and Holding three or four times a second.)
    let (mut c, tx, _) = ready_to_dance();
    tx.send(Command::Dance(true)).unwrap();
    let changes = card_changes(&mut c, 10.0);
    assert!(changes.iter().all(|at| at.len() <= 1), "dance: {changes:?}");
    assert!(c.views.iter().filter(|v| v.id <= 6).all(|v| v.active && v.aim.is_some()));
    tx.send(Command::Dance(false)).unwrap();
    // On to rest, and then holding there: never a word for less than half a second, and Holding
    // in the end, with nothing shown as where it is being taken.
    let changes = card_changes(&mut c, 8.0);
    assert!(no_blink(&changes), "after the dance: {changes:?}");
    assert!(c.views.iter().filter(|v| v.id <= 6).all(|v| !v.active && v.aim.is_none()));

    let (mut c, tx, _) = ready_to_dance();
    tx.send(Command::Spray(true)).unwrap();
    let changes = card_changes(&mut c, 20.0);
    assert!(no_blink(&changes), "spray: {changes:?}");
}

#[test]
fn the_load_on_a_card_is_steadied() {
    let (mut c, tx, _) = ready_to_dance();
    tx.send(Command::Dance(true)).unwrap();
    let (mut raw, mut shown) = (Vec::new(), Vec::new());
    for i in 0..(6.0 / TICK_S) as usize {
        run(&mut c, TICK_S);
        if i % 5 == 0 {
            c.touch_keys();
        }
        let v = c.views.iter().find(|v| v.id == 2).unwrap();
        raw.push(v.load as f32);
        shown.push(v.load_shown);
    }
    let wobble = |x: &[f32]| x.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f32>() / x.len() as f32;
    assert!(wobble(&shown) < 0.5 * wobble(&raw), "{} vs {}", wobble(&shown), wobble(&raw));
}

// -- holding without pushing (1.0.0-beta.55) ----------------------------------------------

/// The goal a joint is sent, less where it is (counts): how hard it is being pushed.
fn pushed(c: &Controller, id: u8) -> f32 {
    c.joints[&id].sent as f32 - pos(c, id) as f32
}

#[test]
fn a_joint_held_against_something_stops_pushing_and_is_held_where_it_is() {
    // The real arm, 1.0.0-beta.54: the shoulder ended a Rest a little short of its rest pose, its
    // trim grew to all there is (four degrees) to push it the rest of the way, and it pushed on
    // so, at 43% load, for the half hour the arm was left at rest with the program closed. It
    // read 57 °C when the program was started again, and cut out on the next spray.
    let (mut c, _tx) = held(false);
    let start = sim(&mut c).servo(2).shaft;
    sim(&mut c).servo(2).stops = Some((start - 2000.0, start + 20.0));
    c.joints.get_mut(&2).unwrap().axis.pos = pos(&c, 2) as f32 + 27.0;
    run(&mut c, 2.5);
    // At first it pushes, with what trim it is given...
    assert!(pushed(&c, 2).abs() > 15.0, "{}", pushed(&c, 2));
    // ...then gives up and is held where it is.
    run(&mut c, 3.0);
    assert!(said(&c, "could not be brought the last"));
    assert!(pushed(&c, 2).abs() <= 3.0, "{}", pushed(&c, 2));
    assert_eq!(c.joints[&2].trim, 0.0);
    // And stays so: it is not pushed again while it stands.
    run(&mut c, 30.0);
    assert!(pushed(&c, 2).abs() <= 3.0, "{}", pushed(&c, 2));
    // Moved again, it is held as before (trimmed onto where it is sent).
    tx_jog(&mut c, 2, -1, 0.4);
    assert!(!c.joints[&2].no_trim);
}

fn tx_jog(c: &mut Controller, id: u8, direction: i8, seconds: f32) {
    let _ = c.handle(Command::Jog { id, direction });
    run(c, seconds);
    let _ = c.handle(Command::Jog { id, direction: 0 });
    run(c, 0.3);
}

#[test]
fn an_arm_held_up_in_free_air_is_not_let_down() {
    // Nothing in the way: the trim does its work and nothing is given up on.
    let (mut c, _tx) = held(false);
    run(&mut c, 20.0);
    assert!(!said(&c, "could not be brought"));
    assert!(c.joints.values().all(|j| !j.no_trim));
}

#[test]
fn a_rest_that_ends_short_holds_the_joint_where_it_stopped() {
    let (mut c, tx) = held(false);
    let rest = c.rest_targets();
    let (id, target) = rest[1];
    // Something stops the shoulder 3 degrees before its rest pose, whichever side it comes from.
    let here = sim(&mut c).servo(id).shaft;
    let short = if here > target as f32 {
        (target as f32 + degrees_as_counts(3.0) as f32, here + 4000.0)
    } else {
        (here - 4000.0, target as f32 - degrees_as_counts(3.0) as f32)
    };
    sim(&mut c).servo(id).stops = Some(short);
    tx.send(Command::GoRest).unwrap();
    run(&mut c, 8.0);
    assert!(said(&c, "At rest") || said(&c, "short of its rest pose"));
    assert!(pushed(&c, id).abs() <= 3.0, "{}", pushed(&c, id));
    run(&mut c, 20.0);
    assert!(pushed(&c, id).abs() <= 3.0, "{}", pushed(&c, id));
}

#[test]
fn the_supply_is_read_while_the_arm_stands_and_a_changed_one_is_found_at_once() {
    let (mut c, _tx) = held(false);
    for id in 1..=6u8 {
        sim(&mut c).servo(id).volts = 5.0;
    }
    run(&mut c, 3.0);
    assert!((c.supply_rest - 5.0).abs() < 0.1, "{}", c.supply_rest);
    for id in 1..=6u8 {
        sim(&mut c).servo(id).volts = 4.4;
    }
    run(&mut c, 5.0);
    assert!((c.supply_rest - 4.4).abs() < 0.1, "{}", c.supply_rest);
}

#[test]
fn one_coat_waits_where_its_strokes_end_while_the_object_turns_and_is_clear_of_it() {
    use super::spray::{skeleton, CLEAR_SPARE_M};
    let (mut c, tx, _rest) = ready_to_dance();
    c.config = as_it_comes(&c);
    spray_briefly(&tx, 3, 1);
    run(&mut c, 0.05);
    let board = board_of(&c);
    let (g, _) = c.spray_geometry().unwrap();
    let mut nearest = f32::MAX;
    let mut turning = 0;
    let mut seen = Vec::new();
    let mut seconds = 0.0;
    while let Some(doing) = spraying(&c) {
        if seen.last() != Some(&doing) {
            seen.push(doing.clone());
        }
        if doing.contains("is turning") {
            turning += 1;
            let tip = skeleton(g.angles(g.ids().map(|id| pos(&c, id) as f32)))[4];
            nearest = nearest.min((tip[0] - board.centre).hypot(tip[1]));
        }
        run(&mut c, 0.05);
        c.touch_keys();
        seconds += 0.05;
        if seen.iter().any(|s| s.contains("conveyor")) {
            break;
        }
        assert!(seconds < 200.0);
    }
    assert!(turning > 0);
    assert!(
        nearest >= board.swept() + CLEAR_SPARE_M - 0.005,
        "{nearest} m from the middle, the corners come {} m",
        board.swept()
    );
    println!("one coat, object 1: {seconds:.1} s to the conveyor; nearest the tool came to the middle while it turned {:.0} mm (corners {:.0})", nearest * 1000.0, board.swept() * 1000.0);
}

// -- the LiDAR (1.0.0-beta.56) --------------------------------------------------------------

/// Run until `until` says so, a tick at a time with the window there, for `most` seconds at the
/// most; how long it took.
fn run_until(c: &mut Controller, most: f32, until: impl Fn(&Controller) -> bool) -> f32 {
    let mut waited = 0.0;
    while !until(c) {
        run(c, 0.01);
        c.touch_keys();
        waited += 0.01;
        assert!(waited < most, "waited {most} s");
    }
    waited
}

#[test]
fn the_lidar_holds_the_spraying_arm_while_a_person_is_inside_and_it_carries_on_after() {
    let (mut c, tx, _rest) = ready_to_dance();
    c.config = as_it_comes(&c);
    tx.send(Command::Lidar(LidarAsk::On(true))).unwrap();
    spray_briefly(&tx, 3, 1);
    run(&mut c, 0.05);
    assert!(said(&c, "LiDAR (simulated) on"));
    spray_until(&mut c, "across 1 of 3");
    assert!(!c.estop, "an empty cell holds nothing up");
    tx.send(Command::Lidar(LidarAsk::Person)).unwrap();
    run_until(&mut c, 15.0, |c| c.estop);
    assert!(c.lidar_stopped && c.spray_stopped.is_some());
    assert!(said(&c, "inside its danger zone"));
    // Every joint at a stand within the arm's stopping time; after that, held where it
    // stood (a count or two of trimming as a joint settles onto its hold, nothing more).
    run(&mut c, crate::lidar::ARM_STOP_S);
    for id in 1..=6u8 {
        let speed = sim(&mut c).servo(id).speed.abs();
        assert!(speed < 30.0, "servo {id} still turning at {speed} counts/s");
    }
    let stood: Vec<i32> = (1..=6u8).map(|id| pos(&c, id)).collect();
    run(&mut c, 0.5);
    for id in 1..=6u8 {
        let moved = (pos(&c, id) - stood[id as usize - 1]).abs();
        assert!(moved <= 4, "servo {id} moved {moved} counts while held");
    }
    // Keys move nothing while it is held.
    let before = pos(&c, 1);
    let _ = c.handle(Command::Jog { id: 1, direction: 1 });
    run(&mut c, 0.5);
    let _ = c.handle(Command::Jog { id: 1, direction: 0 });
    assert!((pos(&c, 1) - before).abs() <= 3, "{} to {}", before, pos(&c, 1));
    // Held while they are inside; on by itself once they have gone, and the spray finishes.
    run_until(&mut c, 30.0, |c| !c.estop);
    assert!(said(&c, "has been clear for a second"));
    assert!(said(&c, "The spray carries on from where it was stopped"));
    spray_until(&mut c, "conveyor");
}

#[test]
fn stop_pressed_while_the_lidar_holds_the_arm_is_not_lifted_by_the_lidar() {
    let (mut c, tx) = held(false);
    tx.send(Command::Lidar(LidarAsk::On(true))).unwrap();
    run(&mut c, 0.5);
    tx.send(Command::Lidar(LidarAsk::Person)).unwrap();
    run_until(&mut c, 15.0, |c| c.estop);
    tx.send(Command::Estop(true)).unwrap();
    run(&mut c, 0.05);
    assert!(said(&c, "Stopped by hand"));
    run(&mut c, 20.0);
    assert!(c.lidar.as_ref().is_some_and(|l| !l.guard.holds()), "they have gone");
    assert!(c.estop, "stopped by hand, it waits for the person to resume it");
    tx.send(Command::Estop(false)).unwrap();
    run(&mut c, 0.05);
    assert!(!c.estop);
}

#[test]
fn resume_is_not_taken_while_something_is_inside_and_the_arm_goes_on_once_it_is_clear() {
    let (mut c, tx) = held(false);
    tx.send(Command::Lidar(LidarAsk::On(true))).unwrap();
    run(&mut c, 0.5);
    tx.send(Command::Lidar(LidarAsk::Person)).unwrap();
    run_until(&mut c, 15.0, |c| c.estop);
    tx.send(Command::Estop(false)).unwrap();
    run(&mut c, 0.05);
    assert!(c.estop && said(&c, "still inside the danger zone"));
    run_until(&mut c, 30.0, |c| !c.estop);
}

#[test]
fn a_lidar_that_stops_sending_scans_holds_the_arm_until_it_sends_them_again() {
    let (mut c, tx) = held(false);
    tx.send(Command::Lidar(LidarAsk::On(true))).unwrap();
    run(&mut c, 1.0);
    assert!(!c.estop);
    tx.send(Command::Lidar(LidarAsk::Fault(true))).unwrap();
    let after = run_until(&mut c, 1.0, |c| c.estop);
    assert!(after <= crate::lidar::SILENT_S as f32 + 0.05, "{after}");
    assert!(said(&c, "no scans are coming"));
    tx.send(Command::Lidar(LidarAsk::Fault(false))).unwrap();
    let back = run_until(&mut c, 3.0, |c| !c.estop);
    assert!(back >= crate::lidar::CLEAR_S as f32 - 0.05, "{back}");
}

#[test]
fn switched_off_the_lidar_lets_go_of_the_arm_and_holds_nothing_up() {
    let (mut c, tx) = held(false);
    tx.send(Command::Lidar(LidarAsk::On(true))).unwrap();
    run(&mut c, 0.5);
    tx.send(Command::Lidar(LidarAsk::Object)).unwrap();
    tx.send(Command::Lidar(LidarAsk::Person)).unwrap();
    run_until(&mut c, 15.0, |c| c.estop);
    tx.send(Command::Lidar(LidarAsk::On(false))).unwrap();
    run(&mut c, 0.05);
    assert!(!c.estop && c.lidar.is_none() && !c.config.lidar);
    assert!(c.shared.lock().unwrap().lidar.is_none());
}

#[test]
fn the_lidars_floor_is_a_factorys_round_an_arm_the_size_of_a_fanuc_floor_arm() {
    use crate::lidar::{Guard, Kind, Verdict, World, APPROACH_M_S, ARM_STOP_S};
    let (mut c, _tx, _rest) = ready_to_dance();
    c.config = as_it_comes(&c);
    let (f, _, site) = c.lidar_fields();
    // The arm reaches 2.80 m, as a FANUC P-250iB paint robot does; the fields are that arm's.
    assert!((f.reach - 2.80).abs() < 1e-3, "reach {}", f.reach);
    assert!((f.protect - (2.80 + 0.512 + 0.03)).abs() < 1e-3, "danger zone {}", f.protect);
    assert!((f.warn - f.protect - 0.3).abs() < 1e-4);
    // It stands on the factory's floor on its platform (no table); the scanner looks out
    // just over the platform, between the shin and the knee of anyone on the floor.
    let high = site.plane_z - site.floor_z;
    assert!((0.3..0.45).contains(&high), "the scan {high} m off the floor");
    assert!(site.plane_z < 0.0, "the scan under the arm's foot");
    assert!(site.floor_z < -0.4 && site.floor_z > -0.7, "its foot {} m off the floor", -site.floor_z);
    // The floor goes well beyond the fields on every side, and has its doors.
    let [x0, x1, y0, y1] = site.walls;
    assert!(-x0 > f.warn + 3.0 && x1 > f.warn + 3.0 && -y0 > f.warn + 3.0 && y1 > f.warn + 3.0);
    // (And everything the conveyor stands on is inside the walls.)
    for (lo, hi) in &site.keep_clear {
        assert!(lo[0] > x0 + 1.0 && hi[0] < x1 - 1.0 && lo[1] > y0 + 1.0 && hi[1] < y1 - 1.0, "{lo:?} {hi:?}");
    }
    assert_eq!(site.doors.len(), 3);
    // The booth is in front of the arm, beyond half its reach.
    let [front, _, _] = site.booth.expect("as it comes, there is a booth");
    assert!(front > f.reach * 0.5 && front < f.protect, "booth front {front}");
    // What stands about the cell stands as the team's model has it: some of it right beside
    // the platform, inside the fields; all of it inside the walls, clear of the arm's base, of
    // the doorways and of each other.
    let near = |lo: &[f32; 2], hi: &[f32; 2]| {
        let d = |a: f32, b: f32| if a > 0.0 { a } else if b < 0.0 { -b } else { 0.0 };
        d(lo[0], hi[0]).hypot(d(lo[1], hi[1]))
    };
    let inside = site.scanned().filter(|(lo, hi, _)| near(lo, hi) < f.protect).count();
    assert!(inside >= 4, "{inside} things the scanner sees stand in the danger zone");
    assert!(site.fixed.len() >= 30 && site.scanned().count() < site.fixed.len());
    for (n, (lo, hi, tall)) in site.fixed.iter().enumerate() {
        assert!(lo[0] < hi[0] && lo[1] < hi[1] && *tall > 0.0, "{lo:?} {hi:?}");
        assert!(lo[0] > x0 && hi[0] < x1 && lo[1] > y0 && hi[1] < y1, "{lo:?} {hi:?} is through a wall");
        assert!(near(lo, hi) > site.base_r + 0.6, "{lo:?} {hi:?} stands on the arm");
        for door in &site.doors {
            let at = site.door_at(door, 0.6);
            assert!(
                at[0] < lo[0] - 0.5 || at[0] > hi[0] + 0.5 || at[1] < lo[1] - 0.5 || at[1] > hi[1] + 0.5,
                "{lo:?} {hi:?} stands in a doorway"
            );
        }
        for (other_lo, other_hi, _) in site.fixed.iter().skip(n + 1) {
            let apart = lo[0] >= other_hi[0] || other_lo[0] >= hi[0] || lo[1] >= other_hi[1] || other_lo[1] >= hi[1];
            assert!(apart, "{lo:?} {hi:?} and {other_lo:?} {other_hi:?} stand in each other");
        }
    }
    let scans = |world: &mut World, guard: &mut Guard, t: &mut f64, s: f64, each: &mut dyn FnMut(&World, &Guard)| {
        let end = *t + s;
        while *t < end {
            for _ in 0..10 {
                *t += 0.01;
                world.step(0.01, &f);
            }
            if let Some(scan) = world.scan(*t) {
                guard.take(&scan, &f);
            }
            each(world, guard);
        }
    };
    // Empty, with its walls, the booth and everything that stands about: the scanner is
    // taught the floor as it is, and is never held by it, never warned.
    let mut world = World::new(site.clone(), 11);
    let mut guard = Guard::new(0.0);
    guard.learn(site.still());
    let mut t = 0.0;
    scans(&mut world, &mut guard, &mut t, 120.0, &mut |_, g| assert_eq!(g.verdict, Verdict::Clear));
    for seed in 1..25u64 {
        // Someone walks in by a door: held before they could reach anything the arm can,
        // for as long as they are inside, and free once they have gone.
        let mut world = World::new(site.clone(), seed * 7919);
        let mut guard = Guard::new(0.0);
        guard.learn(site.still());
        let mut t = 0.0;
        world.send_person(&f);
        assert_eq!(world.bodies.len(), 1, "seed {seed}: no one came");
        let mut held = false;
        scans(&mut world, &mut guard, &mut t, 45.0, &mut |w, g| {
            if let Some(p) = w.bodies.first() {
                if p.nearest() < f.reach + APPROACH_M_S * ARM_STOP_S {
                    assert!(g.holds(), "seed {seed}: {:.2} m from the arm and not held", p.nearest());
                }
            }
            held |= g.holds();
        });
        assert!(held && world.bodies.is_empty() && !guard.holds(), "seed {seed}: {:?}", guard.verdict);
        // Someone crosses the floor from door to door, outside the fields: nothing is held.
        world.pass_by(&f);
        assert_eq!(world.bodies.len(), 1, "seed {seed}: no way past was found");
        scans(&mut world, &mut guard, &mut t, 45.0, &mut |_, g| assert!(!g.holds(), "seed {seed}: held for a passer-by"));
        assert!(world.bodies.is_empty(), "seed {seed}: the passer-by never left");
        // A crate put down: inside the danger zone it holds the arm until it is taken away.
        world.drop_object(&f);
        assert!(world.bodies.len() == 1 && world.bodies[0].kind == Kind::Object, "seed {seed}");
        let nearest = world.bodies[0].nearest();
        scans(&mut world, &mut guard, &mut t, 1.0, &mut |_, _| {});
        if nearest < f.protect - 0.1 {
            assert!(guard.holds(), "seed {seed}: a crate {nearest:.2} m from the arm and not held");
        } else if nearest > f.protect + 0.15 {
            assert!(!guard.holds(), "seed {seed}: held for a crate {nearest:.2} m off");
        }
        world.clear();
        scans(&mut world, &mut guard, &mut t, 1.6, &mut |_, _| {});
        assert!(!guard.holds(), "seed {seed}");
    }
}

#[test]
fn the_danger_zone_follows_the_slider_at_once_and_is_kept_when_it_is_let_go() {
    let (mut c, tx, _rest) = ready_to_dance();
    c.config = as_it_comes(&c);
    tx.send(Command::Lidar(LidarAsk::On(true))).unwrap();
    run(&mut c, 0.3);
    let advised = c.lidar.as_ref().unwrap().fields.protect;
    assert!((advised - 3.342).abs() < 1e-3 && c.config.lidar_zone_m == 0.0);
    // Dragged to 5 m: the zone is there within a scan, in the guard's fields and in the
    // picture, the warning zone 0.3 m further out; nothing is said until the hand lets go.
    tx.send(Command::Lidar(LidarAsk::Zone(5.0, false))).unwrap();
    run(&mut c, 0.15);
    let f = c.lidar.as_ref().unwrap().fields;
    assert!((f.protect - 5.0).abs() < 1e-6 && (f.warn - 5.3).abs() < 1e-6 && (f.advised - advised).abs() < 1e-6);
    let shown = c.shared.lock().unwrap().lidar.clone().expect("a picture");
    assert!((shown.fields.protect - 5.0).abs() < 1e-6);
    assert!(!said(&c, "danger zone set by hand"));
    tx.send(Command::Lidar(LidarAsk::Zone(5.0, true))).unwrap();
    run(&mut c, 0.05);
    assert!(said(&c, "danger zone set by hand to 5.0 m") && c.config.lidar_zone_m == 5.0);
    // The floor as it stands is still no one, the walls the zone now reaches included.
    run(&mut c, 3.0);
    assert!(!c.estop && !c.lidar_stopped, "held by an empty floor");
    // Someone walks in: held when they come inside the 5 m, well before the standard's 3.34.
    tx.send(Command::Lidar(LidarAsk::Person)).unwrap();
    run_until(&mut c, 20.0, |c| c.estop);
    assert!(c.lidar_stopped);
    let at = c.lidar.as_ref().unwrap().world.bodies[0].nearest();
    assert!(at > advised + 0.4 && at < 5.0, "held with them {at} m off");
    assert!(said(&c, "inside its danger zone (5.00 m)"));
    tx.send(Command::Lidar(LidarAsk::Clear)).unwrap();
    run(&mut c, 1.5);
    assert!(!c.estop && !c.lidar_stopped);
    // Nearer than the standard's figure can be set too (the log says what that is for), no
    // nearer than a metre; and nought puts it back.
    tx.send(Command::Lidar(LidarAsk::Zone(2.0, true))).unwrap();
    run(&mut c, 0.15);
    assert!((c.lidar.as_ref().unwrap().fields.protect - 2.0).abs() < 1e-6);
    assert!(said(&c, "nearer than that is for the simulation only"));
    tx.send(Command::Lidar(LidarAsk::Zone(0.2, true))).unwrap();
    run(&mut c, 0.15);
    assert!((c.lidar.as_ref().unwrap().fields.protect - 1.0).abs() < 1e-6);
    tx.send(Command::Lidar(LidarAsk::Zone(0.0, true))).unwrap();
    run(&mut c, 0.15);
    let f = c.lidar.as_ref().unwrap().fields;
    assert!((f.protect - advised).abs() < 1e-6 && c.config.lidar_zone_m == 0.0);
    assert!(said(&c, "back to the standard's figure"));
}

#[test]
fn the_lidar_puts_a_dance_on_hold_while_someone_is_inside_and_the_dance_goes_on_after() {
    let (mut c, tx, _rest) = ready_to_dance();
    tx.send(Command::Lidar(LidarAsk::On(true))).unwrap();
    tx.send(Command::Dance(true)).unwrap();
    run(&mut c, 3.0);
    assert!(matches!(c.program, Program::Dance(_)), "it dances");
    // Someone walks into the danger zone: the arm is held, and the dance is on hold, not over.
    tx.send(Command::Lidar(LidarAsk::Person)).unwrap();
    run_until(&mut c, 15.0, |c| c.estop);
    assert!(c.lidar_stopped && c.dance_held && !matches!(c.program, Program::Dance(_)));
    assert!(said(&c, "the dance is on hold"));
    run(&mut c, 0.3);
    c.publish();
    let on_hold = c.shared.lock().unwrap().dancing.clone();
    assert!(on_hold.as_deref().is_some_and(|d| d.contains("on hold")), "{on_hold:?}");
    // Held: once it has come to a stand, nothing moves while they stand there (a joint
    // settles onto its hold by a few counts, half a degree, and no more).
    run(&mut c, 0.7);
    let stood: Vec<i32> = (1..=6u8).map(|id| pos(&c, id)).collect();
    run(&mut c, 1.0);
    for id in 1..=6u8 {
        let moved = (pos(&c, id) - stood[id as usize - 1]).abs();
        assert!(moved <= 6, "servo {id} moved {moved} counts while held");
    }
    // They leave: a second after the zone is clear the dance goes on by itself.
    run_until(&mut c, 30.0, |c| !c.estop);
    run(&mut c, 0.5);
    assert!(matches!(c.program, Program::Dance(_)) && !c.dance_held);
    assert!(said(&c, "The dance goes on."));
    let before = pos(&c, 1);
    let mut moved = false;
    for _ in 0..300 {
        run(&mut c, 0.01);
        moved |= (pos(&c, 1) - before).abs() > 20;
    }
    assert!(moved, "it is dancing again");
    // Switched off while it is on hold: it is over, and does not come back when they leave.
    tx.send(Command::Lidar(LidarAsk::Person)).unwrap();
    run_until(&mut c, 15.0, |c| c.estop);
    assert!(c.dance_held);
    tx.send(Command::Dance(false)).unwrap();
    run(&mut c, 0.05);
    assert!(!c.dance_held && said(&c, "Dance switched off. The arm stays where the LiDAR holds it."));
    run_until(&mut c, 30.0, |c| !c.estop);
    run(&mut c, 0.5);
    assert!(!matches!(c.program, Program::Dance(_)));
    // And STOP pressed during the hold ends the dance, as STOP always does.
    tx.send(Command::Dance(true)).unwrap();
    run(&mut c, 3.0);
    tx.send(Command::Lidar(LidarAsk::Person)).unwrap();
    run_until(&mut c, 15.0, |c| c.estop);
    tx.send(Command::Estop(true)).unwrap();
    run(&mut c, 0.05);
    assert!(!c.dance_held && said(&c, "Stopped by hand"));
}

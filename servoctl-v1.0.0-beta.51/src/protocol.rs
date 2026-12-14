#![allow(dead_code)]
//! Feetech STS-series serial protocol: packet codec, register map and the unit conversions.
//!
//! Byte order: the STS series (STS3215, STS3250) is **little-endian** for two-byte registers,
//! which is what Feetech's SDK means by `protocol_end = 0`. The older SCS series is big-endian
//! and is not supported here.
//!
//! Conventions carried over from the Comfac bridge so the two agree on a servo:
//! * `Homing_Offset` is sign-magnitude, sign in bit 11, so it holds -2047..2047.
//! * `Present_Load` is sign-magnitude, sign in bit 10.
//! * A calibrated servo reads 2048 at its home pose; limits are written 2° inside the stops.

pub const HEADER: [u8; 2] = [0xFF, 0xFF];
pub const BROADCAST_ID: u8 = 0xFE;
pub const MAX_SERVO_ID: u8 = 252;
pub const FACTORY_ID: u8 = 1;

pub const INST_PING: u8 = 0x01;
pub const INST_READ: u8 = 0x02;
pub const INST_WRITE: u8 = 0x03;
pub const INST_SYNC_READ: u8 = 0x82;
pub const INST_SYNC_WRITE: u8 = 0x83;

// Control table (EEPROM)
pub const REG_FIRMWARE_MAJOR: u8 = 0;
pub const REG_FIRMWARE_MINOR: u8 = 1;
pub const REG_MODEL: u8 = 3; // 2 bytes
pub const REG_ID: u8 = 5;
pub const REG_BAUD: u8 = 6;
/// How long a servo waits before answering, × 2 µs. Factory 250 (0.5 ms): six servos answering a
/// sync read add 3 ms to every tick for nothing. 0 is what LeRobot sets on this arm.
pub const REG_RETURN_DELAY: u8 = 7;
pub const REG_MIN_POSITION: u8 = 9; // 2 bytes
pub const REG_MAX_POSITION: u8 = 11; // 2 bytes
pub const REG_MAX_TEMPERATURE: u8 = 13;
pub const REG_MAX_TORQUE: u8 = 16; // 2 bytes, 0..1000 = 0..100 %
pub const REG_P_GAIN: u8 = 21; // factory 32
pub const REG_D_GAIN: u8 = 22; // factory 32
pub const REG_I_GAIN: u8 = 23; // factory 0
pub const REG_MIN_START_TORQUE: u8 = 24; // factory 16, 0.1 %
pub const REG_INTEGRAL_LIMIT: u8 = 25; // factory 0 = none; limit = value × 4
pub const REG_HOMING_OFFSET: u8 = 31; // 2 bytes, sign bit 11
pub const REG_OPERATING_MODE: u8 = 33;
/// Output after an overload trips, % (factory 20): the "weak arm" after a long push.
pub const REG_PROTECT_TORQUE: u8 = 34;
/// How long the load may stay over the threshold before it trips, × 10 ms (factory 200).
pub const REG_PROTECT_TIME: u8 = 35;
/// The load threshold, % (factory 80).
pub const REG_OVERLOAD_TORQUE: u8 = 36;
// Control table (RAM)
pub const REG_TORQUE_ENABLE: u8 = 40;
pub const REG_ACCELERATION: u8 = 41;
pub const REG_GOAL_POSITION: u8 = 42; // 2 bytes
pub const REG_GOAL_TIME: u8 = 44; // 2 bytes
pub const REG_GOAL_VELOCITY: u8 = 46; // 2 bytes, counts/s
pub const REG_TORQUE_LIMIT: u8 = 48; // 2 bytes, RAM, 0..1000; reset from Max_Torque at power-up
pub const REG_LOCK: u8 = 55;
pub const REG_PRESENT_POSITION: u8 = 56; // 2 bytes
pub const REG_PRESENT_SPEED: u8 = 58; // 2 bytes
pub const REG_PRESENT_LOAD: u8 = 60; // 2 bytes, sign bit 10
pub const REG_PRESENT_VOLTAGE: u8 = 62;
pub const REG_PRESENT_TEMPERATURE: u8 = 63;
pub const REG_STATUS: u8 = 65;
pub const REG_MOVING: u8 = 66;
/// An acceleration profile of the servo's own, on top of the acceleration register (41). Not in
/// Feetech's published table (RAM, back to its factory 50 at every power-up). Measured by others:
/// at 50 it adds some 50 ms before a servo starts to follow; 0 turns it off, but only while 41 is
/// 0 as well. LeRobot writes 254.
pub const REG_MAX_ACCELERATION: u8 = 85;
/// Not in Feetech's published table either (RAM, factory 20): one project measured that 20 halves
/// how fast the servo slews towards a new goal, and set it to 1.
pub const REG_HIDDEN_RAMP: u8 = 81;
/// Phase (EEPROM). One secondary source says bit 2 counts Goal_Velocity in fifties and bit 3 makes
/// a speed of 0 mean "stand". The SO-101's servos come with both set and take goal speed in counts
/// a second, 0 for as fast as they can: that reading of the bits is wrong for them, and nothing
/// here goes by it. Read for the hardware report only.
pub const REG_PHASE: u8 = 18;
pub const PHASE_SPEED_IN_FIFTIES: u8 = 0b0000_0100;
pub const PHASE_ZERO_SPEED_STANDS: u8 = 0b0000_1000;
/// The current at which the servo protects itself (2 bytes, 6.5 mA a count).
pub const REG_PROTECTION_CURRENT: u8 = 28;

/// The block from Present_Position (56) through Moving (66), read in one transaction.
pub const STATUS_BLOCK_START: u8 = REG_PRESENT_POSITION;
pub const STATUS_BLOCK_LEN: u8 = REG_MOVING - REG_PRESENT_POSITION + 1; // 11
/// The block from Acceleration (41) through Goal_Velocity (46-47): one sync write sets all three.
pub const GOAL_BLOCK_START: u8 = REG_ACCELERATION;
pub const GOAL_BLOCK_LEN: u8 = 7;

pub const COUNTS_PER_TURN: i32 = 4096;
pub const POSITION_MAX: i32 = COUNTS_PER_TURN - 1;
pub const CENTRE: i32 = COUNTS_PER_TURN / 2;
pub const DEG_PER_COUNT: f32 = 360.0 / COUNTS_PER_TURN as f32;
pub const OFFSET_SIGN_BIT: i32 = 0x800;
pub const OFFSET_MAX: i32 = OFFSET_SIGN_BIT - 1;
pub const LOAD_SIGN_BIT: i32 = 0x400;

pub const DEFAULT_BAUD: u32 = 1_000_000;
/// The acceleration register (41) is in units of 100 counts/s² (8.7 °/s²); 0 means no ramp at all.
pub const ACCELERATION_UNIT: f32 = 100.0;
/// Every move ramps up to its speed, and back down from it, in this long, whatever the speed. So a
/// fast joint and a slow one start and stop together, and the distance a joint coasts after a key
/// is let go is always its speed times half of this.
pub const RAMP_SECONDS: f32 = 0.10;
/// Goal_Velocity ceiling in counts/s (about 264 °/s). The STS3215's no-load speed at 7.4 V is
/// 45 rpm = 270 °/s, so this is all it has.
pub const MAX_GOAL_VELOCITY: i32 = 3000;
/// Goal_Velocity has a resolution of 50 counts/s (0.732 rpm); below this the servo does not move.
pub const MIN_GOAL_VELOCITY: i32 = 50;

/// The acceleration register value that reaches `velocity` (counts/s) in `RAMP_SECONDS`.
pub fn acceleration_for(velocity: i32) -> u8 {
    ((velocity.abs() as f32 / RAMP_SECONDS / ACCELERATION_UNIT).round() as i32).clamp(2, 254) as u8
}

/// How far a servo moving at `speed` (counts/s) travels while it brakes at `acceleration`.
/// With no ramp (0) it stops where it is.
pub fn stop_distance(speed: f32, acceleration: u8) -> i32 {
    if acceleration == 0 {
        return 0;
    }
    (speed * speed / (2.0 * acceleration as f32 * ACCELERATION_UNIT)).ceil() as i32
}
pub const FULL_TORQUE: u16 = 1000;
/// The acceleration every streamed goal carries: as good as none. The path is planned in this
/// program and sent a hundred times a second; the servo only has to follow it. (LeRobot's setting.)
pub const STREAM_ACCELERATION: u8 = 254;
pub const REG_MAX_VOLTAGE: u8 = 14;
pub const REG_MIN_VOLTAGE: u8 = 15;
pub const REG_UNLOAD_CONDITION: u8 = 19;
pub const REG_PRESENT_CURRENT: u8 = 69; // 2 bytes, 6.5 mA per count

pub fn model_name(model: u16) -> &'static str {
    match model {
        777 => "STS3215",
        2825 => "STS3250",
        11272 => "SM8512BL",
        1284 => "SCS0009",
        _ => "unknown",
    }
}

pub fn describe_error(error: u8) -> String {
    const BITS: [(u8, &str); 5] = [
        (0x01, "input voltage"),
        (0x02, "angle sensor"),
        (0x04, "overheat"),
        (0x08, "overcurrent"),
        (0x20, "overload"),
    ];
    let names: Vec<&str> = BITS
        .iter()
        .filter(|(b, _)| error & b != 0)
        .map(|(_, n)| *n)
        .collect();
    if error == 0 {
        String::new()
    } else if names.is_empty() {
        format!("error 0x{error:02X}")
    } else {
        names.join(", ")
    }
}

// -- unit conversions ---------------------------------------------------------

pub fn counts_to_degrees(counts: i32) -> f32 {
    (counts - CENTRE) as f32 * DEG_PER_COUNT
}

pub fn degrees_to_counts(degrees: f32) -> i32 {
    (degrees / DEG_PER_COUNT).round() as i32 + CENTRE
}

pub fn degrees_as_counts(degrees: f32) -> i32 {
    (degrees / DEG_PER_COUNT).round() as i32
}

/// A signed offset as the register holds it: magnitude in bits 0..10, sign in bit 11.
pub fn encode_offset(offset: i32) -> Result<u16, String> {
    if !(-OFFSET_MAX..=OFFSET_MAX).contains(&offset) {
        return Err(format!(
            "offset {offset} is outside -{OFFSET_MAX}..{OFFSET_MAX}"
        ));
    }
    Ok(if offset < 0 {
        ((-offset) | OFFSET_SIGN_BIT) as u16
    } else {
        offset as u16
    })
}

pub fn decode_offset(raw: u16) -> i32 {
    let raw = raw as i32;
    let magnitude = raw & OFFSET_MAX;
    if raw & OFFSET_SIGN_BIT != 0 {
        -magnitude
    } else {
        magnitude
    }
}

pub fn decode_load(raw: u16) -> i32 {
    let raw = raw as i32;
    let magnitude = raw & (LOAD_SIGN_BIT - 1);
    if raw & LOAD_SIGN_BIT != 0 {
        -magnitude
    } else {
        magnitude
    }
}

/// The offset that makes a servo now reading `present` (under `current_offset`) read the centre.
///
/// Present_Position = actual - Homing_Offset, so actual = present + current_offset (mod one turn);
/// the new offset is actual - 2048, clamped to what the register can hold (-2048 is nudged to -2047).
pub fn zero_offset_for(present: i32, current_offset: i32) -> i32 {
    offset_for_reading(present, current_offset, CENTRE)
}

/// The offset that makes a servo now reading `present` (under `current_offset`) read `want` instead.
///
/// The same sum as the zero, for any reading: actual = present + current_offset, and the new offset is
/// actual - want, taken round the turn into what the register can hold (-2048 is nudged to -2047).
pub fn offset_for_reading(present: i32, current_offset: i32, want: i32) -> i32 {
    let actual = (present + current_offset).rem_euclid(COUNTS_PER_TURN);
    let mut offset = (actual - want).rem_euclid(COUNTS_PER_TURN);
    if offset >= COUNTS_PER_TURN / 2 {
        offset -= COUNTS_PER_TURN;
    }
    offset.clamp(-OFFSET_MAX, OFFSET_MAX)
}

// -- packets --------------------------------------------------------------------

fn checksum(bytes: &[u8]) -> u8 {
    !(bytes.iter().fold(0u32, |a, &b| a + b as u32) as u8)
}

/// `FF FF ID LEN INSTR PARAMS... CHK`, where LEN counts INSTR, PARAMS and CHK.
pub fn instruction_packet(id: u8, instruction: u8, params: &[u8]) -> Vec<u8> {
    let len = (params.len() + 2) as u8;
    let mut out = Vec::with_capacity(params.len() + 6);
    out.extend_from_slice(&HEADER);
    out.push(id);
    out.push(len);
    out.push(instruction);
    out.extend_from_slice(params);
    out.push(checksum(&out[2..]));
    out
}

pub fn ping_packet(id: u8) -> Vec<u8> {
    instruction_packet(id, INST_PING, &[])
}

pub fn read_packet(id: u8, address: u8, length: u8) -> Vec<u8> {
    instruction_packet(id, INST_READ, &[address, length])
}

pub fn write_packet(id: u8, address: u8, data: &[u8]) -> Vec<u8> {
    let mut params = Vec::with_capacity(data.len() + 1);
    params.push(address);
    params.extend_from_slice(data);
    instruction_packet(id, INST_WRITE, &params)
}

/// One request to several servos; each answers a status packet with `length` bytes, in ID order.
pub fn sync_read_packet(ids: &[u8], address: u8, length: u8) -> Vec<u8> {
    let mut params = Vec::with_capacity(ids.len() + 2);
    params.push(address);
    params.push(length);
    params.extend_from_slice(ids);
    instruction_packet(BROADCAST_ID, INST_SYNC_READ, &params)
}

/// One packet carrying `length` bytes for each `(id, data)`, applied by every servo at the same instant.
pub fn sync_write_packet(address: u8, length: u8, entries: &[(u8, Vec<u8>)]) -> Vec<u8> {
    let mut params = Vec::with_capacity(2 + entries.len() * (length as usize + 1));
    params.push(address);
    params.push(length);
    for (id, data) in entries {
        debug_assert_eq!(data.len(), length as usize);
        params.push(*id);
        params.extend_from_slice(data);
    }
    instruction_packet(BROADCAST_ID, INST_SYNC_WRITE, &params)
}

pub fn word_bytes(value: u16) -> [u8; 2] {
    value.to_le_bytes()
}

pub fn word_from(bytes: &[u8]) -> u16 {
    u16::from_le_bytes([bytes[0], bytes[1]])
}

/// A parsed status packet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub id: u8,
    pub error: u8,
    pub params: Vec<u8>,
}

/// Every well-formed status packet in `data`, in order, plus whether any bytes failed to parse.
///
/// Walks the stream for the header rather than assuming packets are back to back, because a reply
/// that collided with another is exactly the case this has to survive.
pub fn parse_status_packets(data: &[u8]) -> (Vec<Status>, bool) {
    let mut found = Vec::new();
    let mut garbled = false;
    let mut i = 0;
    while i < data.len() {
        if i + 6 <= data.len() && data[i] == 0xFF && data[i + 1] == 0xFF && data[i + 2] != 0xFF {
            let id = data[i + 2];
            let len = data[i + 3] as usize;
            if len >= 2 && i + 4 + len <= data.len() && id <= MAX_SERVO_ID {
                let body = &data[i + 2..i + 4 + len]; // ID LEN ERR PARAMS CHK
                let (payload, chk) = body.split_at(body.len() - 1);
                if checksum(payload) == chk[0] {
                    found.push(Status {
                        id,
                        error: data[i + 4],
                        params: data[i + 5..i + 3 + len].to_vec(),
                    });
                    i += 4 + len;
                    continue;
                }
            }
        }
        garbled = true;
        i += 1;
    }
    (found, garbled)
}

/// The decoded status block (registers 56..66) of one servo.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StatusBlock {
    pub position: i32,
    pub speed: i32,
    pub load: i32,
    pub voltage: f32,
    pub temperature: u8,
    pub moving: bool,
}

/// Present_Position carries a sign in bit 15: a servo whose frame has been shifted can report a
/// position below zero. Taken as raw it would read as tens of thousands of counts.
pub fn decode_position(raw: u16) -> i32 {
    let magnitude = (raw & 0x7FFF) as i32;
    if raw & 0x8000 != 0 {
        -magnitude
    } else {
        magnitude
    }
}

pub fn decode_status_block(data: &[u8]) -> Option<StatusBlock> {
    if data.len() < STATUS_BLOCK_LEN as usize {
        return None;
    }
    let at = |reg: u8| (reg - STATUS_BLOCK_START) as usize;
    let speed_raw = word_from(&data[at(REG_PRESENT_SPEED)..]) as i32;
    Some(StatusBlock {
        position: decode_position(word_from(&data[at(REG_PRESENT_POSITION)..])),
        speed: if speed_raw & 0x8000 != 0 {
            -(speed_raw & 0x7FFF)
        } else {
            speed_raw
        },
        load: decode_load(word_from(&data[at(REG_PRESENT_LOAD)..])),
        voltage: data[at(REG_PRESENT_VOLTAGE)] as f32 / 10.0,
        temperature: data[at(REG_PRESENT_TEMPERATURE)],
        moving: data[at(REG_MOVING)] != 0,
    })
}

/// Present_Load as a percentage of full output (the register is 0..1000 with a sign bit).
/// The load as a signed percentage: which way the servo is pushing, and how hard.
pub fn signed_load_percent(load: i32) -> i32 {
    (load / 10).clamp(-100, 100)
}

pub fn load_percent(load: i32) -> i32 {
    (load.abs() / 10).min(100)
}

/// The 7-byte goal block: acceleration, goal position, goal time (0), goal velocity.
pub fn goal_block(acceleration: u8, position: i32, velocity: i32) -> Vec<u8> {
    let p = word_bytes(position.clamp(0, POSITION_MAX) as u16);
    let v = word_bytes(velocity.clamp(0, MAX_GOAL_VELOCITY) as u16);
    vec![acceleration, p[0], p[1], 0, 0, v[0], v[1]]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_packet_matches_the_bridge() {
        // bus_service.ping_frame(254) -> FF FF FE 02 01 FE
        assert_eq!(
            ping_packet(BROADCAST_ID),
            vec![0xFF, 0xFF, 0xFE, 0x02, 0x01, 0xFE]
        );
    }

    #[test]
    fn write_packet_checksum() {
        // write goal 2048 to id 1: FF FF 01 05 03 2A 00 08 CHK; CHK = ~(1+5+3+0x2A+0+8)
        let p = write_packet(1, REG_GOAL_POSITION, &word_bytes(2048));
        assert_eq!(&p[..8], &[0xFF, 0xFF, 0x01, 0x05, 0x03, 0x2A, 0x00, 0x08]);
        assert_eq!(
            p[8],
            !(1u8
                .wrapping_add(5)
                .wrapping_add(3)
                .wrapping_add(0x2A)
                .wrapping_add(8))
        );
    }

    #[test]
    fn status_packets_parse_and_survive_garbage() {
        let a = [0xFF, 0xFF, 0x03, 0x02, 0x00, !(0x03u8 + 0x02 + 0x00)];
        let mut stream = vec![0x12, 0x34];
        stream.extend_from_slice(&a);
        stream.extend_from_slice(&[0xFF, 0xFF, 0x05, 0x02, 0x00, 0x00]); // bad checksum
        let (found, garbled) = parse_status_packets(&stream);
        assert_eq!(
            found,
            vec![Status {
                id: 3,
                error: 0,
                params: vec![]
            }]
        );
        assert!(garbled);
    }

    #[test]
    fn status_with_params() {
        let params = [0x00, 0x08]; // position 2048 LE
        let mut body = vec![0x04, 0x04, 0x00];
        body.extend_from_slice(&params);
        let chk = checksum(&body);
        let mut pkt = vec![0xFF, 0xFF];
        pkt.extend_from_slice(&body);
        pkt.push(chk);
        let (found, garbled) = parse_status_packets(&pkt);
        assert!(!garbled);
        assert_eq!(found[0].params, params);
        assert_eq!(word_from(&found[0].params), 2048);
    }

    #[test]
    fn offsets_round_trip() {
        for o in [-2047, -1, 0, 1, 2047] {
            assert_eq!(decode_offset(encode_offset(o).unwrap()), o);
        }
        assert!(encode_offset(2048).is_err());
        assert_eq!(decode_offset(0x800 | 5), -5);
    }

    #[test]
    fn zero_offset_makes_present_read_centre() {
        // Servo reads 1980 with no offset: actual 1980, new offset -68, so 1980 - (-68) = 2048.
        assert_eq!(zero_offset_for(1980, 0), -68);
        // Already offset by 100 and reading 2148: actual 2248, new offset 200.
        assert_eq!(zero_offset_for(2148, 100), 200);
        // Wrap-around: actual 50 -> offset -1998.
        assert_eq!(zero_offset_for(50, 0), -1998);
        // The one unrepresentable case is nudged.
        assert_eq!(zero_offset_for(0, 0), -2047);
    }

    #[test]
    fn an_offset_can_make_a_pose_read_anything() {
        // Reads 1000 with no offset, wanted at 160: the offset is 840, and 1000 - 840 = 160.
        assert_eq!(offset_for_reading(1000, 0, 160), 840);
        // Round the turn: actual 100 wanted at 3900 is the same as shifting by +296.
        assert_eq!(offset_for_reading(100, 0, 3900), 296);
        assert_eq!((100 - 296i32).rem_euclid(COUNTS_PER_TURN), 3900);
        // Every pose and every wanted reading comes out right to within the one nudged count.
        for present in (0..COUNTS_PER_TURN).step_by(97) {
            for current in [-2047, -500, 0, 731, 2047] {
                for want in (0..COUNTS_PER_TURN).step_by(211) {
                    let offset = offset_for_reading(present, current, want);
                    assert!(encode_offset(offset).is_ok());
                    let actual = (present + current).rem_euclid(COUNTS_PER_TURN);
                    let reads = (actual - offset).rem_euclid(COUNTS_PER_TURN);
                    let miss = (reads - want).rem_euclid(COUNTS_PER_TURN);
                    assert!(
                        miss <= 1 || miss == COUNTS_PER_TURN - 1,
                        "{present} {current} {want}"
                    );
                }
            }
        }
    }

    #[test]
    fn load_sign_bit_10() {
        assert_eq!(decode_load(0x400 | 123), -123);
        assert_eq!(decode_load(123), 123);
    }

    #[test]
    fn degrees_round_trip() {
        assert_eq!(degrees_to_counts(0.0), 2048);
        assert!((counts_to_degrees(2048 + 1024) - 90.0).abs() < 1e-4);
        assert_eq!(degrees_as_counts(1.0), 11);
    }

    #[test]
    fn sync_write_layout() {
        let p = sync_write_packet(
            GOAL_BLOCK_START,
            GOAL_BLOCK_LEN,
            &[
                (1, goal_block(40, 2048, 800)),
                (2, goal_block(40, 1000, 200)),
            ],
        );
        assert_eq!(p[2], BROADCAST_ID);
        assert_eq!(p[4], INST_SYNC_WRITE);
        assert_eq!(p[5], GOAL_BLOCK_START);
        assert_eq!(p[6], GOAL_BLOCK_LEN);
        assert_eq!(p[7], 1);
        assert_eq!(p[7 + 8], 2);
        assert_eq!(p.len(), 7 + 2 * 8 + 1);
    }
}

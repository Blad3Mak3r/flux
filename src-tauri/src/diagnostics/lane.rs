//! The log lane: turns what a running output reports into log lines.
//!
//! It runs on a lane thread, never in an audio callback. The callbacks only set flags and bump
//! counters, and this compares them with what it saw last time.

use std::time::{Duration, Instant};

use log::Level;

use xhape_engine::output::{Faults, Position};

/// Faults are logged at most this often, so a device that keeps failing does not flood the log.
const FAULT_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Default)]
pub struct LogLane {
    position: Option<Position>,
    /// The faults already in the log.
    reported: Faults,
    last_fault_line: Option<Instant>,
}

impl LogLane {
    /// The lines for what changed since the last call.
    pub fn next(
        &mut self,
        position: Position,
        faults: Faults,
        now: Instant,
    ) -> Vec<(Level, String)> {
        let mut lines = Vec::new();
        // The first position is the state the output started in, which the start already logged.
        if let Some(before) = self.position.replace(position) {
            if before.state != position.state {
                lines.push((
                    Level::Info,
                    format!("transport {:?} at frame {}", position.state, position.frame),
                ));
            }
            for (name, was, is) in [
                (
                    "audio device lost",
                    before.device_lost,
                    position.device_lost,
                ),
                (
                    "operator device lost",
                    before.operator_lost,
                    position.operator_lost,
                ),
                (
                    "metronome device lost",
                    before.metronome_lost,
                    position.metronome_lost,
                ),
                (
                    "device renders faster than real time",
                    before.clock_unpaced,
                    position.clock_unpaced,
                ),
            ] {
                if is && !was {
                    lines.push((Level::Warn, name.into()));
                }
            }
            lines.extend(lost_lines("LTC output", before.ltc_lost, position.ltc_lost));
            lines.extend(lost_lines("MTC output", before.mtc_lost, position.mtc_lost));
        }

        let due = self
            .last_fault_line
            .is_none_or(|last| now.duration_since(last) >= FAULT_INTERVAL);
        if due && let Some(line) = self.fault_line(faults) {
            self.reported = faults;
            self.last_fault_line = Some(now);
            lines.push((Level::Warn, line));
        }
        lines
    }

    /// What went wrong since the last fault line, if anything.
    fn fault_line(&self, faults: Faults) -> Option<String> {
        let new = [
            (faults.xruns - self.reported.xruns, "audio dropouts"),
            (
                faults.stream_errors - self.reported.stream_errors,
                "stream errors",
            ),
            (
                faults.mtc_errors - self.reported.mtc_errors,
                "MIDI messages not sent",
            ),
            (
                faults.cue_errors - self.reported.cue_errors,
                "cue messages not sent",
            ),
        ];
        let parts: Vec<String> = new
            .into_iter()
            .filter(|&(count, _)| count > 0)
            .map(|(count, what)| format!("{count} {what}"))
            .collect();
        (!parts.is_empty()).then(|| parts.join(", "))
    }
}

/// The VJ grid's streamed sound: reads that found their block missing, and the memory its blocks
/// take. It writes one line when blocks were missed since the last, or the memory moved by a lot,
/// and never more often than the faults.
#[derive(Default)]
pub struct StreamLane {
    misses: u64,
    megabytes: usize,
    last_line: Option<Instant>,
}

/// How much the memory of the blocks must change for a line of its own, in MiB.
const MEMORY_STEP: usize = 16;

impl StreamLane {
    pub fn next(&mut self, misses: u64, bytes: usize, now: Instant) -> Option<(Level, String)> {
        let megabytes = bytes >> 20;
        let missed = misses.saturating_sub(self.misses);
        let moved = megabytes.abs_diff(self.megabytes) >= MEMORY_STEP;
        let due = self
            .last_line
            .is_none_or(|last| now.duration_since(last) >= FAULT_INTERVAL);
        if !due || (missed == 0 && !moved) {
            return None;
        }
        self.misses = misses;
        self.megabytes = megabytes;
        self.last_line = Some(now);
        let line = format!(
            "VJ sound streaming: {missed} blocks late ({misses} in total), {megabytes} MiB of blocks in memory"
        );
        Some((if missed > 0 { Level::Warn } else { Level::Info }, line))
    }
}

/// A line for each output (1-based, as the user counts them) that became lost between `before`
/// and `now`, and one for each that came back.
fn lost_lines(what: &str, before: u32, now: u32) -> impl Iterator<Item = (Level, String)> + '_ {
    (0..u32::BITS).filter_map(move |bit| {
        let (was, is) = (before >> bit & 1 == 1, now >> bit & 1 == 1);
        match (was, is) {
            (false, true) => Some((Level::Warn, format!("{what} {} lost", bit + 1))),
            (true, false) => Some((Level::Info, format!("{what} {} back", bit + 1))),
            _ => None,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use xhape_engine::transport::TransportState;

    fn at(state: TransportState) -> Position {
        Position {
            state,
            frame: 100,
            position_samples: 0,
            device_lost: false,
            ltc_lost: 0,
            mtc_lost: 0,
            metronome_lost: false,
            operator_lost: false,
            clock_unpaced: false,
        }
    }

    #[test]
    fn next_should_log_nothing_for_the_first_position() {
        let mut lane = LogLane::default();
        let lines = lane.next(
            at(TransportState::Stopped),
            Faults::default(),
            Instant::now(),
        );
        assert!(lines.is_empty());
    }

    #[test]
    fn next_should_log_a_state_change_once() {
        let mut lane = LogLane::default();
        let now = Instant::now();
        lane.next(at(TransportState::Stopped), Faults::default(), now);

        let lines = lane.next(at(TransportState::Playing), Faults::default(), now);
        assert_eq!(
            lines,
            [(Level::Info, "transport Playing at frame 100".into())]
        );
        assert!(
            lane.next(at(TransportState::Playing), Faults::default(), now)
                .is_empty()
        );
    }

    #[test]
    fn next_should_log_a_lost_device_when_the_flag_is_raised() {
        let mut lane = LogLane::default();
        let now = Instant::now();
        lane.next(at(TransportState::Playing), Faults::default(), now);
        let lost = Position {
            device_lost: true,
            ..at(TransportState::Playing)
        };

        let lines = lane.next(lost, Faults::default(), now);
        assert_eq!(lines, [(Level::Warn, "audio device lost".into())]);
        assert!(lane.next(lost, Faults::default(), now).is_empty());
    }

    #[test]
    fn next_should_name_the_output_that_was_lost_and_when_it_is_back() {
        let mut lane = LogLane::default();
        let now = Instant::now();
        lane.next(at(TransportState::Playing), Faults::default(), now);
        let lost = Position {
            ltc_lost: 0b10,
            mtc_lost: 0b1,
            ..at(TransportState::Playing)
        };

        let lines = lane.next(lost, Faults::default(), now);
        assert_eq!(
            lines,
            [
                (Level::Warn, "LTC output 2 lost".into()),
                (Level::Warn, "MTC output 1 lost".into())
            ]
        );
        assert!(lane.next(lost, Faults::default(), now).is_empty());

        let lines = lane.next(at(TransportState::Playing), Faults::default(), now);
        assert_eq!(
            lines,
            [
                (Level::Info, "LTC output 2 back".into()),
                (Level::Info, "MTC output 1 back".into())
            ]
        );
    }

    #[test]
    fn next_should_batch_faults_to_one_line_a_second() {
        let mut lane = LogLane::default();
        let start = Instant::now();
        let position = at(TransportState::Playing);
        let faults = |xruns| Faults {
            xruns,
            ..Faults::default()
        };

        let lines = lane.next(position, faults(2), start);
        assert_eq!(lines, [(Level::Warn, "2 audio dropouts".into())]);
        // More dropouts inside the second wait for the next line, and are not lost.
        assert!(
            lane.next(position, faults(5), start + Duration::from_millis(500))
                .is_empty()
        );
        let lines = lane.next(position, faults(5), start + FAULT_INTERVAL);
        assert_eq!(lines, [(Level::Warn, "3 audio dropouts".into())]);
    }

    #[test]
    fn stream_lane_should_log_misses_and_big_memory_moves_and_nothing_else() {
        let mut lane = StreamLane::default();
        let start = Instant::now();
        assert!(lane.next(0, 3 << 20, start).is_none());
        let (level, line) = lane.next(4, 3 << 20, start).unwrap();
        assert_eq!(level, Level::Warn);
        assert!(line.contains("4 blocks late (4 in total)"), "{line}");
        // The same counts again, and a miss inside the interval, say nothing.
        let later = start + FAULT_INTERVAL;
        assert!(lane.next(4, 3 << 20, later).is_none());
        assert!(lane.next(9, 3 << 20, start).is_none());
        let (level, line) = lane.next(4, 40 << 20, later).unwrap();
        assert_eq!(level, Level::Info);
        assert!(line.contains("40 MiB"), "{line}");
    }
}

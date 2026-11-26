//! Kirby neutral-getup cross-up: roll toward the ledge, then grab immediately
//! after the native roll ends. Native status changes advance the sequence.
use crate::{
    ledge_trap::{LedgeContext, LedgeOutput, LedgeSettings, Opponent, CLIFF_CLIMB, LEDGE_BUTTONS},
    manual_controls::LEFT_STICK_DIRECTIONS,
    native_input::MAPPER_ZR,
    timing::motion_elapsed,
};

const ESCAPE_F: i32 = 0x20;
const ESCAPE_B: i32 = 0x21;
const GRAB_START: i32 = 0x37;
const DASH_GRAB_START: i32 = 0x39;
const TURN_GRAB_START: i32 = 0x3b;

pub(crate) struct CrossupGrab {
    toward_ledge: f32,
    previous: Option<(i32, u64, f32, f32)>,
    age: f32,
    phase: u8,
    phase_age: f32,
    done: bool,
    output: LedgeOutput,
}

impl CrossupGrab {
    pub fn new(_target: u32, _edge: f32, inward: f32) -> Self {
        Self {
            toward_ledge: -inward,
            previous: None,
            age: 0.0,
            phase: 0,
            phase_age: 0.0,
            done: false,
            output: LedgeOutput::default(),
        }
    }
    pub fn finished(&self) -> bool {
        self.done
    }
    pub fn action_name(&self) -> &'static str {
        match (self.done, self.phase) {
            (true, _) => "crossup_grab_handoff",
            (_, 0) => "crossup_roll_request",
            (_, 1) => "crossup_roll_native",
            _ => "crossup_grab_request",
        }
    }
    fn finish(&mut self) -> LedgeOutput {
        self.done = true;
        self.output = LedgeOutput::default();
        self.output
    }
    pub fn sample(
        &mut self,
        s: LedgeSettings,
        c: LedgeContext,
        _enemy: Option<Opponent>,
    ) -> LedgeOutput {
        if self.done || !c.held || !c.gameplay || c.situation != 0 || !c.can_control {
            return self.finish();
        }
        if matches!(c.status, GRAB_START | DASH_GRAB_START | TURN_GRAB_START) {
            return self.finish();
        }
        if c.stopped {
            return self.output;
        }
        let clock = (c.status, c.motion_kind, c.motion_frame, c.motion_rate);
        let delta = motion_elapsed(self.previous, clock, 0.0);
        let initial = self.previous.is_none();
        self.previous = Some(clock);
        if !delta.is_finite() || !(0.0..=8.0).contains(&delta) {
            return self.finish();
        }
        if !initial && delta == 0.0 {
            return self.output;
        }
        self.age += delta;
        self.phase_age += delta;
        if self.age > 90.0 {
            return self.finish();
        }
        self.output = controls([0.0; 2], 0);
        match self.phase {
            0 => {
                if matches!(c.status, ESCAPE_F | ESCAPE_B) {
                    self.phase = 1;
                    self.phase_age = 0.0;
                } else if c.can_act
                    && c.safe_ground[usize::from(self.toward_ledge > 0.0)]
                    && crate::move_input::delivery_pressed(self.phase_age)
                {
                    self.output = controls([self.toward_ledge, 0.0], MAPPER_ZR);
                }
            }
            1 => {
                if !matches!(c.status, ESCAPE_F | ESCAPE_B) {
                    self.phase = 2;
                    self.phase_age = 0.0;
                    if c.can_grab {
                        self.output = controls([0.0; 2], s.grab_button);
                    }
                }
            }
            _ if c.can_grab => {
                if crate::move_input::delivery_pressed(self.phase_age) {
                    self.output = controls([0.0; 2], s.grab_button);
                }
            }
            _ => {}
        }
        self.output
    }
}

fn controls(stick: [f32; 2], requested: u32) -> LedgeOutput {
    LedgeOutput {
        consume_trigger: true,
        owned: LEDGE_BUTTONS | LEFT_STICK_DIRECTIONS,
        stick: Some(stick),
        requested,
        native_short_hop: false,
    }
}

pub(super) fn respond(
    t: &mut super::LedgeTrap,
    s: LedgeSettings,
    c: LedgeContext,
    e: Opponent,
    out: &mut LedgeOutput,
) {
    if super::super::super::is_hanging(e.status) {
        t.watch_ledge(s, c, e, out);
        return;
    }
    if e.status != CLIFF_CLIMB
        || !t.climb_seen
        || !s.responses.neutral_getup
        || c.stopped
        || !c.can_act
    {
        return;
    }
    let Some(anchor) = t.anchor.or(e.cliff_position) else {
        return;
    };
    let inward = (c.position[0] - anchor[0]).signum();
    if inward.abs() != 1.0 || !c.safe_ground[usize::from(-inward > 0.0)] {
        return;
    }
    let mut action = CrossupGrab::new(e.id, anchor[0], inward);
    *out = action.sample(s, c, Some(e));
    t.crossup_grab = Some(action);
}

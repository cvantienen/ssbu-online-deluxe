use kirby_assist_core::{
    fighter_profiles::{presets::PresetSlot, FighterProfiles},
    ledge_menu::MenuSelection,
    ledge_trap::{LedgeContext, LedgeSettings, LedgeTrap, Opponent, CLIFF_CLIMB, CLIFF_WAIT},
    native_input::{MAPPER_R, MAPPER_ZR},
};

fn settings() -> LedgeSettings {
    let profiles = FighterProfiles::default();
    let profile = profiles.profile(6).unwrap();
    let mut choice = MenuSelection::new(&profile.menu_options);
    choice.choices[0] = profile
        .menu_options
        .list(PresetSlot::Neutral)
        .options
        .iter()
        .position(|c| c.id == "crossup_grab")
        .unwrap();
    choice.settings(
        &profile.menu_options,
        profile.apply(LedgeSettings {
            enabled: true,
            ..Default::default()
        }),
    )
}
fn own(side: f32, status: i32, frame: f32) -> LedgeContext {
    LedgeContext {
        held: true,
        gameplay: true,
        can_act: !matches!(status, 0x20 | 0x21),
        can_control: true,
        stopped: false,
        status,
        situation: 0,
        motion_frame: frame,
        motion_kind: status as u64 + 1,
        motion_rate: 1.0,
        position: [side * 20.0, 0.0],
        velocity: [0.0; 2],
        ground_brake: Some(0.1),
        facing: side,
        previous_status: 0,
        can_grab: !matches!(status, 0x20 | 0x21),
        can_jump: true,
        can_air_attack: true,
        can_tilt: true,
        can_down_tilt: true,
        can_down_special: true,
        can_dash_attack: true,
        can_down_smash: true,
        input_delay: 0.0,
        air_physics: None,
        short_hop_speed: None,
        full_hop_speed: None,
        shield_stun_frames: None,
        shield_attacker: None,
        hit_confirmed: false,
        safe_ground: [true; 2],
    }
}
fn enemy(status: i32) -> Opponent {
    Opponent {
        id: 2,
        status,
        previous_status: CLIFF_WAIT,
        situation: 0,
        position: [8.0, 0.0],
        vulnerable: false,
        velocity: [0.0; 2],
        cliff_position: Some([0.0; 2]),
        vulnerable_in: Some(10.0),
        motion: None,
        attack_active: Some(false),
        air_physics: None,
        actionable_in: Some(20.0),
    }
}
fn armed(side: f32) -> (LedgeTrap, LedgeSettings) {
    let s = settings();
    let mut trap = LedgeTrap::default();
    trap.sample(s, 0, own(side, 0, 0.0), Some(enemy(CLIFF_WAIT)));
    (trap, s)
}

#[test]
fn requests_full_roll_toward_either_ledge_immediately() {
    for side in [-1.0, 1.0] {
        let (mut trap, s) = armed(side);
        let out = trap.sample(s, 1, own(side, 0, 1.0), Some(enemy(CLIFF_CLIMB)));
        assert_eq!(out.stick, Some([-side, 0.0]));
        assert_eq!(out.requested, MAPPER_ZR);
    }
}

#[test]
fn waits_for_native_roll_end_then_grabs_on_that_observation() {
    let (mut trap, s) = armed(1.0);
    trap.sample(s, 1, own(1.0, 0, 1.0), Some(enemy(CLIFF_CLIMB)));
    let rolling = trap.sample(s, 2, own(1.0, 0x20, 1.0), Some(enemy(CLIFF_CLIMB)));
    assert_eq!(rolling.requested, 0);
    let grab = trap.sample(s, 3, own(1.0, 0, 1.0), None);
    assert_eq!(grab.requested, MAPPER_R);
    assert_eq!(grab.stick, Some([0.0; 2]));
}

#[test]
fn duplicate_online_polls_do_not_advance_the_sequence() {
    let (mut trap, s) = armed(1.0);
    let start = own(1.0, 0, 1.0);
    let first = trap.sample(s, 1, start, Some(enemy(CLIFF_CLIMB)));
    for tick in 2..40 {
        assert_eq!(trap.sample(s, tick, start, Some(enemy(CLIFF_CLIMB))), first);
    }
    assert_eq!(trap.sample(s, 40, own(1.0, 0x20, 1.0), None).requested, 0);
    assert_eq!(
        trap.sample(s, 41, own(1.0, 0, 2.0), None).requested,
        MAPPER_R
    );
}

#[test]
fn refuses_a_roll_when_the_ledge_direction_has_no_floor() {
    let (mut trap, s) = armed(1.0);
    let mut unsafe_ctx = own(1.0, 0, 1.0);
    unsafe_ctx.safe_ground[0] = false;
    let out = trap.sample(s, 1, unsafe_ctx, Some(enemy(CLIFF_CLIMB)));
    assert_eq!(out.requested, 0);
    assert_eq!(out.stick, None);
}

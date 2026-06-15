//! 바다 진화 시뮬레이션
//!
//! 셀(Cell)들이 DNA 형질과 신경망 두뇌를 가지고 바다에서 살아간다.
//! 광합성(생산자) → 이빨(포식자) → 빨판(기생자)의 먹이사슬이
//! 규칙이 아닌 형질과 선택압에서 자연히 발생하고,
//! 번식 시 돌연변이를 통해 진화한다.

mod behavior;
mod brain;
mod camera;
mod cell;
mod config;
mod dna;
mod environment;
mod food;
mod physics;
mod schedule;
mod senses;
mod spatial;
mod stats;
mod ui;

use bevy::prelude::*;

fn main() {
    App::new()
        // 안전망: 만일의 명령 레이스에도 시뮬이 죽지 않게 패닉 대신 경고로 처리한다.
        // 정상 동작에선 안 뜬다 — 부속 LOD 를 sim 이후(SimSet::Ui)로 순서 고정해 고아/레이스를
        // 애초에 만들지 않기 때문(이게 근본 해법). 경고가 뜨면 순서 가정이 깨졌다는 신호.
        .set_error_handler(bevy::ecs::error::warn)
        .insert_resource(ClearColor(Color::srgb(0.012, 0.06, 0.12)))
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Cell Evolution - Ocean".into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins((
            schedule::SchedulePlugin,
            environment::EnvironmentPlugin,
            camera::CameraPlugin,
            cell::CellPlugin,
            physics::PhysicsPlugin,
            senses::SensesPlugin,
            behavior::BehaviorPlugin,
            food::FoodPlugin,
            stats::StatsPlugin,
            ui::UiPlugin,
        ))
        .run();
}

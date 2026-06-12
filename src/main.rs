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
mod senses;
mod spatial;
mod stats;
mod ui;

use bevy::prelude::*;
use config::SimSet;

fn main() {
    App::new()
        .insert_resource(ClearColor(Color::srgb(0.012, 0.06, 0.12)))
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Cell Evolution - Ocean".into(),
                ..default()
            }),
            ..default()
        }))
        // 시뮬레이션 단계: 감각/사고 → 이동 → 대사/포식 → 번식/사망 → UI
        .configure_sets(
            Update,
            (
                SimSet::Sense,
                SimSet::Move,
                SimSet::Life,
                SimSet::Population,
                SimSet::Ui,
            )
                .chain(),
        )
        .add_plugins((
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

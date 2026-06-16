//! UI: 좌측 생태계 통계 패널, 우측 선택 개체 패널(상태/형질은 막대 그래프).
//! 좌클릭(제자리)으로 셀 선택, 좌클릭 드래그는 카메라 회전(camera.rs).
//! 선택한 유영성 개체는 우측 패널 아래에 신경망 발화 그래프가 표시된다.

mod actions;
mod bars;
mod charts;
mod debug;
mod hit;
mod metrics;
mod neural;
mod panels;
mod preview;
mod selection;
mod settings;
mod theme;

use bevy::prelude::*;

use crate::schedule::{MAX_TURBO, SimSet, Turbo};

use actions::{cell_actions, update_action_bar};
use bars::update_bars;
use charts::{StatHistory, draw_stat_charts, sample_history, update_stats_legend};
use debug::draw_vision_debug;
use neural::{
    NeuralHud, config_hud_gizmos, draw_neural_net, setup_hud_camera, setup_neural_ui,
    update_neural_slot_display, update_neural_ui,
};
use panels::{
    CellListState, cell_list_filter_keys, scroll_right_panel, setup_ui, track_cursor_over_ui,
    update_cell_detail_menu, update_cell_list_text, update_info_text, update_stats_text,
};
use preview::{setup_preview, update_preview};
use selection::{highlight_selected, pick_cell};
use settings::{setup_settings, settings_buttons, update_rate_label};
use theme::style_buttons;

/// 현재 선택된 셀
#[derive(Resource, Default)]
pub struct Selection(pub Option<Entity>);

/// 마우스 커서가 UI 패널 위에 있는지. 카메라가 패널 위 스크롤/조작을 무시하는 데 쓴다.
#[derive(Resource, Default)]
pub struct CursorOverUi(pub bool);

/// SPACE 일시정지/재개, 1~5 배속 프리셋, [ ] 로 ±1 정수 미세조절. (Turbo = 프레임당 시뮬 틱 수)
fn time_controls(
    keys: Res<ButtonInput<KeyCode>>,
    mut turbo: ResMut<Turbo>,
    mut last: Local<u32>,
) {
    if keys.just_pressed(KeyCode::Space) {
        if turbo.0 == 0 {
            turbo.0 = (*last).max(1); // 재개
        } else {
            *last = turbo.0; // 정지 전 배속 기억
            turbo.0 = 0;
        }
    }
    for (key, n) in [
        (KeyCode::Digit1, 1),
        (KeyCode::Digit2, 5),
        (KeyCode::Digit3, 25),
        (KeyCode::Digit4, 100),
        (KeyCode::Digit5, MAX_TURBO),
    ] {
        if keys.just_pressed(key) {
            turbo.0 = n;
        }
    }
    if keys.just_pressed(KeyCode::BracketRight) {
        turbo.0 = (turbo.0 + 1).min(MAX_TURBO); // ] : +1
    }
    if keys.just_pressed(KeyCode::BracketLeft) {
        turbo.0 = turbo.0.saturating_sub(1); // [ : -1
    }
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Selection>()
            .init_resource::<CellListState>()
            .init_resource::<CursorOverUi>()
            .init_resource::<StatHistory>()
            .init_gizmo_group::<NeuralHud>()
            .add_systems(
                Startup,
                (
                    setup_ui,
                    setup_settings,
                    setup_hud_camera,
                    config_hud_gizmos,
                    setup_neural_ui,
                ),
            )
            .add_systems(Startup, setup_preview.after(setup_ui))
            .add_systems(
                Update,
                (
                    time_controls,
                    cell_list_filter_keys,
                    update_cell_detail_menu,
                    scroll_right_panel,
                    pick_cell,
                    cell_actions,
                    update_action_bar,
                    style_buttons,
                    update_stats_text,
                    update_cell_list_text,
                    update_info_text,
                    update_bars,
                    highlight_selected,
                    update_preview,
                    draw_vision_debug,
                    update_neural_slot_display,

                    draw_neural_net,
                    update_neural_ui,
                )
                    .in_set(SimSet::Ui),
            )
            // 시계열 통계(charts)·커서 추적은 별도 묶음으로 등록 (위 튜플 길이 한계 회피)
            .add_systems(
                Update,
                (
                    sample_history,
                    draw_stat_charts,
                    update_stats_legend,
                    track_cursor_over_ui,
                    settings_buttons,
                    update_rate_label,
                )
                    .in_set(SimSet::Ui),
            );
    }
}

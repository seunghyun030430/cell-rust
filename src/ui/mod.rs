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
mod theme;

use bevy::prelude::*;

use crate::config::SimSet;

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
use theme::style_buttons;

/// 현재 선택된 셀
#[derive(Resource, Default)]
pub struct Selection(pub Option<Entity>);

/// 마우스 커서가 UI 패널 위에 있는지. 카메라가 패널 위 스크롤/조작을 무시하는 데 쓴다.
#[derive(Resource, Default)]
pub struct CursorOverUi(pub bool);

/// SPACE 일시정지, 1~4 배속
fn time_controls(keys: Res<ButtonInput<KeyCode>>, mut vtime: ResMut<Time<Virtual>>) {
    if keys.just_pressed(KeyCode::Space) {
        if vtime.is_paused() {
            vtime.unpause();
        } else {
            vtime.pause();
        }
    }
    for (key, speed) in [
        (KeyCode::Digit1, 0.5),
        (KeyCode::Digit2, 1.0),
        (KeyCode::Digit3, 2.0),
        (KeyCode::Digit4, 4.0),
        (KeyCode::Digit0, 10.0), // 빨리감기: 실효 속도는 MAX_DT·fps 상한(저fps에선 덜 붙음)
    ] {
        if keys.just_pressed(key) {
            vtime.set_relative_speed(speed);
        }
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
                )
                    .in_set(SimSet::Ui),
            );
    }
}

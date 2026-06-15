use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;

use crate::cell::Cell;

use super::Selection;
use super::hit::{cursor_in_rect, ui_node_rect};
use super::panels::RightPanelScroll;

/// 좌클릭(제자리)으로 셀 선택. 드래그였으면 카메라 회전이므로 선택하지 않는다.
pub(super) fn pick_cell(
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    mut drag: Local<f32>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform), With<crate::camera::MainCamera>>,
    cells: Query<(Entity, &Transform), With<Cell>>,
    panel: Query<(&ComputedNode, &UiGlobalTransform), With<RightPanelScroll>>,
    mut selection: ResMut<Selection>,
) {
    if buttons.just_pressed(MouseButton::Left) {
        *drag = 0.0;
    }
    if buttons.pressed(MouseButton::Left) {
        *drag += motion.delta.length();
    }
    if !buttons.just_released(MouseButton::Left) {
        return;
    }
    if *drag > 6.0 {
        return; // 드래그 = 카메라 회전
    }

    let Some(cursor) = window.cursor_position() else {
        return;
    };
    // 우측 상태창(버튼·막대) 위 클릭이면 3D 선택을 건너뛴다
    if let Ok((node, transform)) = panel.single() {
        if cursor_in_rect(cursor, ui_node_rect(node, transform)) {
            return;
        }
    }
    let (camera, camera_transform) = *camera;
    let Ok(ray) = camera.viewport_to_world(camera_transform, cursor) else {
        return;
    };

    let mut best: Option<(f32, Entity)> = None;
    for (entity, transform) in cells.iter() {
        let radius = (transform.scale.x * 1.6).max(0.8);
        let to_center = transform.translation - ray.origin;
        let along = to_center.dot(*ray.direction);
        if along < 0.0 {
            continue;
        }
        let closest = ray.origin + *ray.direction * along;
        if closest.distance_squared(transform.translation) < radius * radius
            && best.is_none_or(|(d, _)| along < d)
        {
            best = Some((along, entity));
        }
    }
    selection.0 = best.map(|(_, e)| e);
}

/// 선택된 셀 주위에 노란 링 표시
pub(super) fn highlight_selected(
    selection: Res<Selection>,
    cells: Query<&Transform, With<Cell>>,
    mut gizmos: Gizmos,
) {
    let Some(entity) = selection.0 else { return };
    let Ok(transform) = cells.get(entity) else {
        return;
    };
    gizmos.sphere(
        Isometry3d::from_translation(transform.translation),
        transform.scale.x * 1.5,
        Color::srgb(1.0, 0.9, 0.2),
    );
}

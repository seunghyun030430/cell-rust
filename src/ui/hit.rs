use bevy::prelude::*;

/// UI 노드의 화면 사각형을 **논리 픽셀**(좌상단 원점)로 반환한다.
/// ComputedNode::size 와 UiGlobalTransform 은 물리 픽셀이라, 논리 픽셀인
/// cursor_position()·기즈모 to_world(window.width/height) 와 맞추려면 변환이 필요하다.
/// (Retina 등 scale_factor>1 에서 이 변환을 빼먹으면 히트테스트·HUD 가 전부 어긋난다.)
pub(super) fn ui_node_rect(node: &ComputedNode, transform: &UiGlobalTransform) -> Rect {
    let (_, _, center) = transform.to_scale_angle_translation();
    let inv = node.inverse_scale_factor;
    Rect::from_center_size(center * inv, node.size * inv)
}

pub(super) fn rects_overlap(a: Rect, b: Rect) -> bool {
    a.min.x < b.max.x && a.max.x > b.min.x && a.min.y < b.max.y && a.max.y > b.min.y
}

pub(super) fn cursor_in_rect(cursor: Vec2, rect: Rect) -> bool {
    cursor.x >= rect.min.x
        && cursor.x <= rect.max.x
        && cursor.y >= rect.min.y
        && cursor.y <= rect.max.y
}

use bevy::prelude::*;

pub(super) fn ui_node_rect(node: &ComputedNode, transform: &UiGlobalTransform) -> Rect {
    let (_, _, center) = transform.to_scale_angle_translation();
    Rect::from_center_size(center, node.size)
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

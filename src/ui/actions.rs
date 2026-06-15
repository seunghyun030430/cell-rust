use bevy::prelude::*;

use crate::camera::OrbitCamera;
use crate::cell::{Cell, CellAssets, MaterialCache, spawn_cell};
use crate::dna::Dna;

use super::Selection;
use super::hit::{cursor_in_rect, ui_node_rect};
use super::panels::{CellDetailView, CellListState};

/// 선택 개체 상태창 상단의 액션 (아이콘 버튼)
#[derive(Component, Clone, Copy)]
pub(super) enum CellAction {
    Focus,
    Clone,
    Delete,
}

#[derive(Component)]
pub(super) struct ActionButton(pub(super) CellAction);

/// 상태창 상단 액션 바 (선택된 셀이 있을 때만 보임)
#[derive(Component)]
pub(super) struct ActionBar;

/// 액션 버튼 호버 안내 툴팁
#[derive(Component)]
pub(super) struct ActionTooltip;

impl CellAction {
    pub(super) fn glyph(self) -> &'static str {
        match self {
            CellAction::Focus => "+",
            CellAction::Clone => "C",
            CellAction::Delete => "\u{00d7}", // ×
        }
    }
    pub(super) fn color(self) -> Color {
        match self {
            CellAction::Focus => Color::srgb(0.3, 0.7, 1.0),
            CellAction::Clone => Color::srgb(0.3, 0.85, 0.45),
            CellAction::Delete => Color::srgb(0.95, 0.35, 0.3),
        }
    }
    pub(super) fn hint(self) -> &'static str {
        match self {
            CellAction::Focus => "focus camera 카메라 포커스",
            CellAction::Clone => "clone 복제",
            CellAction::Delete => "delete 삭제",
        }
    }
}

/// 선택된 셀이 있을 때만 상단 액션 바를 보인다
pub(super) fn update_action_bar(
    state: Res<CellListState>,
    selection: Res<Selection>,
    mut bar: Query<&mut Node, With<ActionBar>>,
) {
    let show = state.view == CellDetailView::Detail && selection.0.is_some();
    for mut node in &mut bar {
        node.display = if show { Display::Flex } else { Display::None };
    }
}

/// 액션 버튼: 호버 시 안내 툴팁, 클릭 시 포커스/복제/삭제 실행
#[allow(clippy::too_many_arguments)]
pub(super) fn cell_actions(
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window>,
    action_buttons: Query<(&ComputedNode, &UiGlobalTransform, &ActionButton)>,
    cells: Query<(&Dna, &Transform, &Cell)>,
    mut selection: ResMut<Selection>,
    mut orbit: ResMut<OrbitCamera>,
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut cache: ResMut<MaterialCache>,
    assets: Res<CellAssets>,
    mut tip: Query<(&mut Node, &mut Text, &mut Visibility), With<ActionTooltip>>,
) {
    let hide_tip =
        |tip: &mut Query<(&mut Node, &mut Text, &mut Visibility), With<ActionTooltip>>| {
            if let Ok((_, _, mut tvis)) = tip.single_mut() {
                *tvis = Visibility::Hidden;
            }
        };

    // 선택된 셀이 없으면 바도 숨김 상태 → 아무 것도 안 함
    let Some(sel) = selection.0 else {
        hide_tip(&mut tip);
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        hide_tip(&mut tip);
        return;
    };

    // 커서가 올라간 버튼 찾기
    let mut hovered: Option<CellAction> = None;
    for (node, transform, btn) in &action_buttons {
        if cursor_in_rect(cursor, ui_node_rect(node, transform)) {
            hovered = Some(btn.0);
        }
    }

    // 호버 안내 툴팁
    if let Ok((mut tnode, mut ttext, mut tvis)) = tip.single_mut() {
        match hovered {
            Some(a) => {
                ttext.0 = a.hint().into();
                tnode.left = Val::Px(cursor.x + 14.0);
                tnode.top = Val::Px(cursor.y + 14.0);
                *tvis = Visibility::Visible;
            }
            None => *tvis = Visibility::Hidden,
        }
    }

    // 클릭 실행
    if !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let Some(action) = hovered else { return };
    match action {
        CellAction::Focus => {
            if let Ok((_, t, _)) = cells.get(sel) {
                orbit.focus = t.translation;
                orbit.follow = Some(sel);
            }
        }
        CellAction::Clone => {
            if let Ok((dna, t, cell)) = cells.get(sel) {
                let pos = t.translation + Vec3::new(1.5, 0.5, 0.0);
                spawn_cell(
                    &mut commands,
                    &mut materials,
                    &mut cache,
                    &assets,
                    dna.clone(),
                    pos,
                    cell.generation,
                    0.6,
                );
            }
        }
        CellAction::Delete => {
            commands.entity(sel).despawn();
            selection.0 = None;
        }
    }
}

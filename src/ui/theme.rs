//! UI 디자인 토큰 + 공용 버튼 상호작용.
//! 패널/툴팁/텍스트 색은 전부 여기서 정의해 화면 톤을 통일한다.
//! - 패널: 짙은 남색 반투명(외곽 바다와 구분), 버튼: 채도 높은 불투명색(패널과 구분)
//! - 버튼: 평소 아웃라인 없음 → 호버 시 밝아지며 1px 흰 아웃라인 → 클릭(누름) 시 살짝 어둡게

use bevy::prelude::*;

use super::hit::{cursor_in_rect, ui_node_rect};

// ── 색 토큰 ──────────────────────────────────────────────────────────
/// 기본 패널 배경. 바다(외곽)보다 어둡고 불투명도를 높여 경계가 분명하다.
pub(super) const PANEL_BG: Color = Color::srgba(0.04, 0.09, 0.16, 0.85);
/// 패널 안에서 한 단계 들어간 영역(프리뷰 슬롯, HUD 배경). 패널보다 어둡다.
pub(super) const PANEL_INSET_BG: Color = Color::srgba(0.0, 0.02, 0.05, 0.6);
/// 호버 툴팁. 거의 불투명해 어떤 배경 위에서도 읽힌다.
pub(super) const TOOLTIP_BG: Color = Color::srgba(0.02, 0.06, 0.12, 0.95);
/// 막대 그래프 트랙(빈 부분)
pub(super) const BAR_TRACK_BG: Color = Color::srgba(1.0, 1.0, 1.0, 0.12);

pub(super) const TEXT_PRIMARY: Color = Color::srgb(0.85, 0.95, 1.0);
pub(super) const TEXT_HEADER: Color = Color::srgb(0.55, 0.75, 0.9);
pub(super) const TEXT_DIM: Color = Color::srgb(0.7, 0.8, 0.85);
pub(super) const TEXT_ACCENT: Color = Color::srgb(1.0, 0.95, 0.7);

pub(super) const PANEL_RADIUS: f32 = 8.0;
pub(super) const TOOLTIP_RADIUS: f32 = 4.0;

// ── 버튼 ────────────────────────────────────────────────────────────
/// 공용 버튼 마커. `base` 색을 기준으로 호버/클릭 상태 색이 자동 적용된다.
#[derive(Component)]
pub(super) struct UiButton {
    base: Color,
}

/// 버튼 시각 요소 묶음: 기본색 배경 + 평소엔 투명한 1px 아웃라인.
/// (Outline 삽입/제거 반복은 비싸므로 색만 토글한다)
pub(super) fn button_visuals(base: Color) -> impl Bundle {
    (
        UiButton { base },
        BackgroundColor(base),
        Outline::new(Val::Px(1.0), Val::Px(1.0), Color::NONE),
    )
}

/// 모든 UiButton에 상태 색 적용: 호버=밝게+흰 아웃라인, 클릭=살짝 어둡게, 평소=기본색.
pub(super) fn style_buttons(
    window: Single<&Window>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut buttons: Query<(
        &UiButton,
        &ComputedNode,
        &UiGlobalTransform,
        &InheritedVisibility,
        &mut BackgroundColor,
        &mut Outline,
    )>,
) {
    let cursor = window.cursor_position();
    for (button, node, transform, vis, mut bg, mut outline) in &mut buttons {
        let hovered = vis.get()
            && cursor.is_some_and(|c| cursor_in_rect(c, ui_node_rect(node, transform)));
        if hovered {
            outline.color = Color::WHITE;
            bg.0 = if mouse.pressed(MouseButton::Left) {
                button.base.mix(&Color::BLACK, 0.18)
            } else {
                button.base.mix(&Color::WHITE, 0.22)
            };
        } else {
            outline.color = Color::NONE;
            bg.0 = button.base;
        }
    }
}

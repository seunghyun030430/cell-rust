//! 설정 패널(좌하단): 런타임 값을 -/+ 버튼으로 조절하며 생태계를 실시간 관찰.
//! 현재 항목 = 무기물 생성률(food/0.5s). CLAUDE.md 규칙대로 둥근 아이콘(−/+) 버튼 + 호버 툴팁.
//! 클릭 히트테스트·툴팁은 actions.rs 와 동일 패턴(`cursor_in_rect`·커서 옆 툴팁)을 따른다.

use bevy::prelude::*;

use crate::food::MineralRate;

use super::hit::{cursor_in_rect, ui_node_rect};
use super::panels::UiPanel;
use super::theme::{self, button_visuals};

/// 클릭당 생성률 증감폭
const RATE_STEP: i32 = 20;
/// 생성률 상한 (성능 보호: 먹이 입자 폭증 방지)
const RATE_MAX: usize = 1000;

/// 생성률 -/+ 버튼 (증감폭 = 부호 포함 step)
#[derive(Component)]
pub(super) struct RateButton(i32);

/// 현재 생성률 수치 라벨
#[derive(Component)]
pub(super) struct RateValueText;

/// 설정 버튼 호버 툴팁
#[derive(Component)]
pub(super) struct SettingsTooltip;

fn round_btn() -> Node {
    Node {
        width: Val::Px(22.0),
        height: Val::Px(22.0),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        border_radius: BorderRadius::all(Val::Px(11.0)),
        ..default()
    }
}

pub(super) fn setup_settings(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(10.0),
                bottom: Val::Px(10.0),
                padding: UiRect::all(Val::Px(8.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(5.0),
                border_radius: BorderRadius::all(Val::Px(theme::PANEL_RADIUS)),
                ..default()
            },
            BackgroundColor(theme::PANEL_BG),
            UiPanel, // 커서가 이 패널 위면 카메라 입력 무시(track_cursor_over_ui)
        ))
        .with_children(|p| {
            p.spawn((
                Text::new("settings 설정"),
                TextFont {
                    font_size: 11.0,
                    ..default()
                },
                TextColor(theme::TEXT_HEADER),
            ));
            // 한 줄: 라벨  [−]  값  [+]
            p.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(6.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    Text::new("food/0.5s"),
                    TextFont {
                        font_size: 12.0,
                        ..default()
                    },
                    TextColor(theme::TEXT_DIM),
                ));
                // − (감소)
                row.spawn((round_btn(), button_visuals(Color::srgb(0.85, 0.45, 0.35)), RateButton(-RATE_STEP)))
                    .with_children(|b| {
                        b.spawn((
                            Text::new("-"),
                            TextFont {
                                font_size: 16.0,
                                ..default()
                            },
                            TextColor(Color::WHITE),
                        ));
                    });
                // 현재 값
                row.spawn((
                    Text::new("--"),
                    TextFont {
                        font_size: 13.0,
                        ..default()
                    },
                    TextColor(theme::TEXT_ACCENT),
                    RateValueText,
                    Node {
                        min_width: Val::Px(30.0),
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                ));
                // + (증가)
                row.spawn((round_btn(), button_visuals(Color::srgb(0.3, 0.75, 0.5)), RateButton(RATE_STEP)))
                    .with_children(|b| {
                        b.spawn((
                            Text::new("+"),
                            TextFont {
                                font_size: 16.0,
                                ..default()
                            },
                            TextColor(Color::WHITE),
                        ));
                    });
            });
        });

    // 호버 툴팁 (평소 숨김)
    commands.spawn((
        SettingsTooltip,
        Node {
            position_type: PositionType::Absolute,
            padding: UiRect::all(Val::Px(4.0)),
            border_radius: BorderRadius::all(Val::Px(theme::TOOLTIP_RADIUS)),
            ..default()
        },
        BackgroundColor(theme::TOOLTIP_BG),
        bevy::ui::GlobalZIndex(20),
        Text::new(""),
        TextFont {
            font_size: 12.0,
            ..default()
        },
        TextColor(theme::TEXT_PRIMARY),
        Visibility::Hidden,
    ));
}

/// -/+ 버튼: 호버 시 안내 툴팁, 클릭 시 생성률 증감 (actions.rs 와 동일 패턴)
pub(super) fn settings_buttons(
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window>,
    buttons: Query<(&ComputedNode, &UiGlobalTransform, &RateButton)>,
    mut rate: ResMut<MineralRate>,
    mut tip: Query<(&mut Node, &mut Text, &mut Visibility), With<SettingsTooltip>>,
) {
    let hide = |tip: &mut Query<(&mut Node, &mut Text, &mut Visibility), With<SettingsTooltip>>| {
        if let Ok((_, _, mut v)) = tip.single_mut() {
            *v = Visibility::Hidden;
        }
    };
    let Some(cursor) = window.cursor_position() else {
        hide(&mut tip);
        return;
    };

    let mut hovered: Option<i32> = None;
    for (node, transform, btn) in &buttons {
        if cursor_in_rect(cursor, ui_node_rect(node, transform)) {
            hovered = Some(btn.0);
        }
    }

    if let Ok((mut tnode, mut ttext, mut tvis)) = tip.single_mut() {
        match hovered {
            Some(d) => {
                ttext.0 = if d < 0 {
                    "food spawn 줄이기".into()
                } else {
                    "food spawn 늘리기".into()
                };
                tnode.left = Val::Px(cursor.x + 14.0);
                tnode.top = Val::Px(cursor.y + 14.0);
                *tvis = Visibility::Visible;
            }
            None => *tvis = Visibility::Hidden,
        }
    }

    if mouse.just_pressed(MouseButton::Left) {
        if let Some(d) = hovered {
            rate.0 = (rate.0 as i32 + d).clamp(0, RATE_MAX as i32) as usize;
        }
    }
}

/// 현재 생성률을 라벨에 반영 (변경 시에만)
pub(super) fn update_rate_label(
    rate: Res<MineralRate>,
    mut label: Query<&mut Text, With<RateValueText>>,
) {
    if !rate.is_changed() {
        return;
    }
    for mut text in &mut label {
        text.0 = rate.0.to_string();
    }
}

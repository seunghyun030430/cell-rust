use bevy::prelude::*;

use crate::cell::Cell;
use crate::dna::Dna;
use crate::physics::Velocity;
use crate::stats::SimStats;

use super::Selection;
use super::metrics::{Metric, metric_color, metric_text, metric_value};

/// 막대 그래프의 채움 노드. 어떤 수치를 나타내는지 Metric 으로 식별한다.
#[derive(Component, Clone, Copy)]
pub(super) struct BarFill(Metric);

#[derive(Component, Clone, Copy)]
pub(super) struct BarValue(Metric);

/// 라벨 + 트랙 + 채움막대 한 줄을 만든다
pub(super) fn spawn_bar(parent: &mut ChildSpawnerCommands, label: &str, metric: Metric) {
    parent
        .spawn(Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(6.0),
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                Text::new(label),
                TextFont {
                    font_size: 11.0,
                    ..default()
                },
                TextColor(Color::srgb(0.7, 0.8, 0.85)),
                Node {
                    width: Val::Px(52.0),
                    ..default()
                },
            ));
            // 트랙 (배경) → 자식 채움막대
            row.spawn((
                Node {
                    width: Val::Px(90.0),
                    height: Val::Px(10.0),
                    ..default()
                },
                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.12)),
            ))
            .with_children(|track| {
                track.spawn((
                    Node {
                        width: Val::Percent(0.0),
                        height: Val::Percent(100.0),
                        ..default()
                    },
                    BackgroundColor(metric_color(metric)),
                    BarFill(metric),
                ));
            });
            row.spawn((
                Text::new("-"),
                TextFont {
                    font_size: 10.0,
                    ..default()
                },
                TextColor(Color::srgb(0.78, 0.86, 0.9)),
                Node {
                    width: Val::Px(56.0),
                    ..default()
                },
                BarValue(metric),
            ));
        });
}

/// 모든 막대의 채움 너비를 현재 수치로 갱신
pub(super) fn update_bars(
    stats: Res<SimStats>,
    selection: Res<Selection>,
    cells: Query<(&Dna, &Cell, &Transform, &Velocity)>,
    mut bars: Query<(&BarFill, &mut Node)>,
    mut values: Query<(&BarValue, &mut Text)>,
) {
    let sel = selection.0.and_then(|e| cells.get(e).ok());
    for (fill, mut node) in &mut bars {
        node.width = Val::Percent(metric_value(fill.0, &stats, sel) * 100.0);
    }
    for (value, mut text) in &mut values {
        text.0 = metric_text(value.0, &stats, sel);
    }
}

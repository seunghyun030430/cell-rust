use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use std::fmt::Write as _;

use crate::cell::Cell;
use crate::config::*;
use crate::dna::Dna;
use crate::physics::Velocity;
use crate::stats::SimStats;

use super::Selection;
use super::actions::{ActionBar, ActionButton, ActionTooltip, CellAction};
use super::bars::spawn_bar;
use super::charts::{self, CHART_H, CHART_W, StatsChartSlot};
use super::hit::{cursor_in_rect, ui_node_rect};
use super::metrics::Metric;
use super::neural::{HUD_BH, HUD_BW, NeuralHudSlot};
use super::theme;

#[derive(Resource, Clone, Copy, PartialEq, Eq)]
pub(super) struct CellListState {
    pub(super) filter: CellListFilter,
    pub(super) view: CellDetailView,
}

impl Default for CellListState {
    fn default() -> Self {
        Self {
            filter: CellListFilter::All,
            view: CellDetailView::Detail,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CellDetailView {
    Detail,
    List,
    Stats,
}

impl CellDetailView {
    pub(super) fn label(self) -> &'static str {
        match self {
            CellDetailView::Detail => "detail",
            CellDetailView::List => "list",
            CellDetailView::Stats => "stats",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CellListFilter {
    All,
    Neural,
    Sessile,
    Ready,
}

impl CellListFilter {
    pub(super) fn label(self) -> &'static str {
        match self {
            CellListFilter::All => "all",
            CellListFilter::Neural => "neural",
            CellListFilter::Sessile => "sessile",
            CellListFilter::Ready => "ready",
        }
    }

    pub(super) fn matches(self, dna: &Dna, cell: &Cell) -> bool {
        match self {
            CellListFilter::All => cell.alive,
            CellListFilter::Neural => cell.alive && !dna.is_sessile(),
            CellListFilter::Sessile => cell.alive && dna.is_sessile(),
            CellListFilter::Ready => cell.alive && cell.can_reproduce() && cell.reproduce_intent,
        }
    }
}

#[derive(Component)]
pub(super) struct StatsText;

#[derive(Component)]
pub(super) struct CellListText;

#[derive(Component)]
pub(super) struct InfoText;

#[derive(Component)]
pub(super) struct DetailOnly;

#[derive(Component)]
pub(super) struct ListOnly;

#[derive(Component)]
pub(super) struct StatsOnly;

#[derive(Component)]
pub(super) struct CellDetailMenuText;

#[derive(Component)]
pub(super) struct CellPreviewSlot;

#[derive(Component)]
pub(super) struct RightPanelScroll;

/// 카메라가 "패널 위 스크롤"을 무시할 수 있도록 패널 영역을 표시한다.
#[derive(Component)]
pub(super) struct UiPanel;

fn panel_node(left: bool, top_px: f32) -> Node {
    let mut node = Node {
        position_type: PositionType::Absolute,
        top: Val::Px(top_px),
        width: Val::Px(232.0),
        padding: UiRect::all(Val::Px(10.0)),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(3.0),
        border_radius: BorderRadius::all(Val::Px(theme::PANEL_RADIUS)),
        ..default()
    };
    if left {
        node.left = Val::Px(10.0);
    } else {
        node.right = Val::Px(10.0);
        node.bottom = Val::Px(10.0);
        node.overflow = Overflow::scroll_y();
    }
    node
}

pub(super) fn setup_ui(mut commands: Commands) {
    let bg = || BackgroundColor(theme::PANEL_BG);
    let header = TextColor(theme::TEXT_HEADER);

    // 좌측: 생태계 통계 (숫자) + 평균 형질 막대
    commands
        .spawn((panel_node(true, 10.0), bg(), UiPanel))
        .with_children(|p| {
            p.spawn((
                Text::new("..."),
                TextFont {
                    font_size: 13.0,
                    ..default()
                },
                TextColor(theme::TEXT_PRIMARY),
                StatsText,
            ));
            p.spawn((
                Text::new("avg traits (evolving)"),
                TextFont {
                    font_size: 11.0,
                    ..default()
                },
                header,
                Node {
                    margin: UiRect::top(Val::Px(4.0)),
                    ..default()
                },
            ));
            for (label, metric) in [
                ("energy", Metric::AvgEnergy),
                ("photo", Metric::AvgPhoto),
                ("teeth", Metric::AvgTeeth),
                ("sucker", Metric::AvgSucker),
                ("eyes", Metric::AvgEyes),
                ("smell", Metric::AvgSmell),
                ("cilia", Metric::AvgCilia),
                ("speed", Metric::AvgSpeed),
                ("size", Metric::AvgSize),
            ] {
                spawn_bar(p, label, metric);
            }
        });

    // 우측: 선택 개체 (숫자) + 상태/형질 막대
    commands
        .spawn((
            panel_node(false, 10.0),
            bg(),
            RightPanelScroll,
            UiPanel,
            ScrollPosition::default(),
        ))
        .with_children(|p| {
            p.spawn((
                Text::new("detail | list"),
                TextFont {
                    font_size: 12.0,
                    ..default()
                },
                TextColor(theme::TEXT_PRIMARY),
                Node {
                    margin: UiRect::bottom(Val::Px(4.0)),
                    ..default()
                },
                CellDetailMenuText,
            ));
            p.spawn((
                Text::new("..."),
                TextFont {
                    font_size: 10.0,
                    ..default()
                },
                TextColor(theme::TEXT_DIM),
                Node {
                    margin: UiRect::top(Val::Px(2.0)),
                    ..default()
                },
                CellListText,
                ListOnly,
            ));
            // 상단 액션 바: 아이콘 버튼 (포커스/복제/삭제). 선택된 셀이 있을 때만 보인다.
            p.spawn((
                ActionBar,
                Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(6.0),
                    margin: UiRect::bottom(Val::Px(4.0)),
                    flex_shrink: 0.0,
                    display: Display::None,
                    ..default()
                },
                DetailOnly,
            ))
            .with_children(|bar| {
                for action in [CellAction::Focus, CellAction::Clone, CellAction::Delete] {
                    bar.spawn((
                        ActionButton(action),
                        Node {
                            width: Val::Px(22.0),
                            height: Val::Px(22.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        theme::button_visuals(action.color()),
                    ))
                    .with_children(|b| {
                        b.spawn((
                            Text::new(action.glyph()),
                            TextFont {
                                font_size: 15.0,
                                ..default()
                            },
                            TextColor(Color::srgb(0.04, 0.08, 0.06)),
                        ));
                    });
                }
            });
            p.spawn((
                Text::new("Click a cell to inspect"),
                TextFont {
                    font_size: 13.0,
                    ..default()
                },
                TextColor(theme::TEXT_ACCENT),
                InfoText,
                DetailOnly,
            ));
            p.spawn((
                DetailOnly,
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(3.0),
                    flex_shrink: 0.0,
                    ..default()
                },
            ))
            .with_children(|p| {
                // 신경망 HUD 슬롯을 detail 컨텐츠 맨 위에 둬 스크롤 없이 바로 보이게 한다
                p.spawn((
                    NeuralHudSlot,
                    Node {
                        width: Val::Px(HUD_BW),
                        height: Val::Px(HUD_BH),
                        margin: UiRect::bottom(Val::Px(6.0)),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    DetailOnly,
                ));
                p.spawn((
                    Text::new("preview"),
                    TextFont {
                        font_size: 11.0,
                        ..default()
                    },
                    header,
                    Node {
                        margin: UiRect::top(Val::Px(4.0)),
                        ..default()
                    },
                    DetailOnly,
                ));
                p.spawn((
                    CellPreviewSlot,
                    Node {
                        width: Val::Px(PREVIEW_W),
                        height: Val::Px(PREVIEW_H),
                        margin: UiRect::top(Val::Px(3.0)),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    BackgroundColor(theme::PANEL_INSET_BG),
                    DetailOnly,
                ));
                p.spawn((
                    Text::new("state"),
                    TextFont {
                        font_size: 11.0,
                        ..default()
                    },
                    header,
                    Node {
                        margin: UiRect::top(Val::Px(4.0)),
                        ..default()
                    },
                    DetailOnly,
                ));
                for (label, metric) in [
                    ("energy", Metric::SelEnergy),
                    ("capacity", Metric::SelCapacity),
                    ("age", Metric::SelAge),
                    ("growth", Metric::SelGrowth),
                    ("depth", Metric::SelDepth),
                    ("light", Metric::SelLight),
                    ("temp", Metric::SelWaterTemp),
                    ("move", Metric::SelActualSpeed),
                    ("yaw", Metric::SelHeading),
                    ("pitch", Metric::SelPitch),
                ] {
                    spawn_bar(p, label, metric);
                }
                p.spawn((
                    Text::new("dna"),
                    TextFont {
                        font_size: 11.0,
                        ..default()
                    },
                    header,
                    Node {
                        margin: UiRect::top(Val::Px(4.0)),
                        ..default()
                    },
                    DetailOnly,
                ));
                for (label, metric) in [
                    ("size", Metric::SelSize),
                    ("cilia", Metric::SelCilia),
                    ("speed dna", Metric::SelSpeed),
                    ("density", Metric::SelDensity),
                    ("photo", Metric::SelPhoto),
                    ("teeth", Metric::SelTeeth),
                    ("hardness", Metric::SelHardness),
                    ("mouth", Metric::SelMouth),
                    ("sucker", Metric::SelSucker),
                    ("eyes", Metric::SelEyes),
                    ("smell", Metric::SelSmell),
                    ("touch", Metric::SelTouch),
                    ("pref temp", Metric::SelTemp),
                ] {
                    spawn_bar(p, label, metric);
                }
            });

            // stats 뷰: 시계열 그래프 (인구수 등). 채널은 charts::CHANNELS 로 확장.
            p.spawn((
                Text::new("history  (count / ~1s, newest right)"),
                TextFont {
                    font_size: 11.0,
                    ..default()
                },
                header,
                Node {
                    margin: UiRect::top(Val::Px(2.0)),
                    ..default()
                },
                StatsOnly,
            ));
            p.spawn((
                StatsChartSlot,
                Node {
                    width: Val::Px(CHART_W),
                    height: Val::Px(CHART_H),
                    margin: UiRect::top(Val::Px(4.0)),
                    flex_shrink: 0.0,
                    ..default()
                },
                BackgroundColor(theme::PANEL_INSET_BG),
                StatsOnly,
            ));
            p.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(1.0),
                    margin: UiRect::top(Val::Px(4.0)),
                    flex_shrink: 0.0,
                    ..default()
                },
                StatsOnly,
            ))
            .with_children(|leg| {
                for i in 0..charts::CHANNELS.len() {
                    leg.spawn((
                        charts::LegendLine(i),
                        Text::new(""),
                        TextFont {
                            font_size: 11.0,
                            ..default()
                        },
                        TextColor(charts::channel_color(i)),
                    ));
                }
            });
        });

    // 하단: 조작법
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(10.0),
                bottom: Val::Px(10.0),
                padding: UiRect::all(Val::Px(8.0)),
                border_radius: BorderRadius::all(Val::Px(theme::PANEL_RADIUS)),
                ..default()
            },
            bg(),
            UiPanel,
        ))
        .with_children(|p| {
            p.spawn((
                Text::new(
                    "LMB click=select, drag=rotate | scroll zoom | WASD move, R/F up/down | SPACE pause | 1-4 speed, 0=10x",
                ),
                TextFont { font_size: 12.0, ..default() },
                TextColor(theme::TEXT_DIM),
            ));
        });

    // 액션 버튼 호버 안내 툴팁 (평소 숨김)
    commands.spawn((
        ActionTooltip,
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

/// 좌측 통계 패널(숫자) 갱신
pub(super) fn update_stats_text(
    stats: Res<SimStats>,
    vtime: Res<Time<Virtual>>,
    mut text: Single<&mut Text, With<StatsText>>,
) {
    let speed = if vtime.is_paused() {
        "PAUSED".to_string()
    } else {
        format!("{:.1}x", vtime.relative_speed())
    };
    text.0 = format!(
        "OCEAN CELL EVOLUTION\n\
         fps {:>4.0}   speed {}\n\
         \n\
         population {:>4} / {}\n\
         births {:>6}  deaths {:>6}\n\
         generation max {} avg {:.1}\n\
         \n\
         emergent groups\n\
         producer {:>4}  predator {:>4}\n\
         parasite {:>4}  drifter  {:>4}\n\
         sessile  {:>4}  motile   {:>4}\n\
         detritus {:>4}",
        stats.fps,
        speed,
        stats.population,
        MAX_POPULATION,
        stats.births,
        stats.deaths,
        stats.max_generation,
        stats.avg_generation,
        stats.producers,
        stats.predators,
        stats.parasites,
        stats.drifters,
        stats.sessile,
        stats.motile,
        stats.detritus,
    );
}

pub(super) fn cell_list_filter_keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<CellListState>,
) {
    if keys.just_pressed(KeyCode::Tab) {
        state.view = match state.view {
            CellDetailView::Detail => CellDetailView::List,
            CellDetailView::List => CellDetailView::Stats,
            CellDetailView::Stats => CellDetailView::Detail,
        };
    }
    if keys.just_pressed(KeyCode::Digit5) {
        state.filter = CellListFilter::All;
    } else if keys.just_pressed(KeyCode::Digit6) {
        state.filter = CellListFilter::Neural;
    } else if keys.just_pressed(KeyCode::Digit7) {
        state.filter = CellListFilter::Sessile;
    } else if keys.just_pressed(KeyCode::Digit8) {
        state.filter = CellListFilter::Ready;
    }
}

pub(super) fn update_cell_detail_menu(
    state: Res<CellListState>,
    mut menu: Single<&mut Text, With<CellDetailMenuText>>,
    // Display 로 토글 → 숨긴 뷰는 레이아웃 공간을 차지하지 않는다(Visibility::Hidden 은 공간을 남김).
    // 액션 바·신경망 슬롯은 각자 시스템이 Display 를 제어하므로 제외한다.
    // 세 뷰 쿼리는 Without 로 서로 겹치지 않게 해 &mut Node 충돌을 피한다.
    mut detail: Query<
        &mut Node,
        (
            With<DetailOnly>,
            Without<ListOnly>,
            Without<StatsOnly>,
            Without<ActionBar>,
            Without<NeuralHudSlot>,
        ),
    >,
    mut list: Query<&mut Node, (With<ListOnly>, Without<DetailOnly>, Without<StatsOnly>)>,
    mut stats_only: Query<&mut Node, (With<StatsOnly>, Without<DetailOnly>, Without<ListOnly>)>,
) {
    menu.0 = format!(
        "[Tab] {}   filter {}   5 all  6 neural  7 sessile  8 ready",
        state.view.label(),
        state.filter.label()
    );
    let disp = |v: CellDetailView| {
        if state.view == v {
            Display::Flex
        } else {
            Display::None
        }
    };
    for mut node in &mut detail {
        node.display = disp(CellDetailView::Detail);
    }
    for mut node in &mut list {
        node.display = disp(CellDetailView::List);
    }
    for mut node in &mut stats_only {
        node.display = disp(CellDetailView::Stats);
    }
}

pub(super) fn update_cell_list_text(
    state: Res<CellListState>,
    cells: Query<(Entity, &Dna, &Cell, &Transform, &Velocity)>,
    mut text: Single<&mut Text, With<CellListText>>,
) {
    let mut total_alive = 0usize;
    let mut total_match = 0usize;
    let mut shown = 0usize;
    let mut out = String::new();
    let _ = writeln!(
        out,
        "filter: {}   5 all  6 neural  7 sessile  8 ready",
        state.filter.label()
    );
    let _ = writeln!(out, "idx  kind gen  E% age depth speed eyes cilia");

    for (entity, dna, cell, transform, velocity) in cells.iter() {
        if cell.alive {
            total_alive += 1;
        }
        if !state.filter.matches(dna, cell) {
            continue;
        }
        total_match += 1;
        if shown >= CELL_LIST_LIMIT {
            continue;
        }

        let kind = if dna.is_sessile() { "SES" } else { "NN " };
        let _ = writeln!(
            out,
            "{:?} {} {:>3} {:>3.0} {:>3.0} {:>4.0} {:>4.1} {:>4} {:>5.1}",
            entity,
            kind,
            cell.generation,
            cell.energy_ratio() * 100.0,
            cell.age,
            -transform.translation.y,
            velocity.0.length(),
            dna.eye_count(),
            dna.cilia_power(),
        );
        shown += 1;
    }

    if total_match == 0 {
        let _ = writeln!(out, "no matching cells");
    } else if total_match > shown {
        let _ = writeln!(out, "... showing {}/{}", shown, total_match);
    }
    let _ = write!(out, "alive {}  matching {}", total_alive, total_match);
    text.0 = out;
}

/// 우측 패널(숫자) 갱신 + 사라진 개체 선택 해제
pub(super) fn update_info_text(
    mut selection: ResMut<Selection>,
    cells: Query<(&Dna, &Cell)>,
    mut text: Single<&mut Text, With<InfoText>>,
) {
    let Some(entity) = selection.0 else {
        text.0 = "Click a cell to inspect".into();
        return;
    };
    let Ok((dna, cell)) = cells.get(entity) else {
        selection.0 = None;
        text.0 = "(cell died)".into();
        return;
    };
    let motility = if dna.is_sessile() {
        "SESSILE - no neural net"
    } else {
        "MOTILE - recurrent neural net below"
    };
    let on = |b: bool| if b { "ON" } else { "off" };
    text.0 = format!(
        "SELECTED CELL  gen {}\n\
         {}\n\
         eyes {}  cilia {} (variable)\n\
         decision: attack {}  reproduce {}",
        cell.generation,
        motility,
        dna.eye_count(),
        dna.cilia_count(),
        on(cell.attack_intent),
        on(cell.reproduce_intent),
    );
}

// 우측 패널 슬롯/스크롤 크기.
const PREVIEW_W: f32 = 212.0;
const PREVIEW_H: f32 = 138.0;
const SCROLL_LINE_PX: f32 = 21.0;
const CELL_LIST_LIMIT: usize = 24;

/// 커서가 어느 UI 패널 위에 있는지 매 프레임 갱신 → 카메라가 패널 위 스크롤(줌)을 무시한다.
pub(super) fn track_cursor_over_ui(
    window: Single<&Window>,
    panels: Query<(&ComputedNode, &UiGlobalTransform), With<UiPanel>>,
    mut over: ResMut<super::CursorOverUi>,
) {
    over.0 = match window.cursor_position() {
        Some(cursor) => panels
            .iter()
            .any(|(node, transform)| cursor_in_rect(cursor, ui_node_rect(node, transform))),
        None => false,
    };
}

pub(super) fn scroll_right_panel(
    window: Single<&Window>,
    mut mouse_wheel: MessageReader<MouseWheel>,
    mut panel: Query<
        (&mut ScrollPosition, &ComputedNode, &UiGlobalTransform),
        With<RightPanelScroll>,
    >,
) {
    let Ok((mut scroll, node, transform)) = panel.single_mut() else {
        for _ in mouse_wheel.read() {}
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        for _ in mouse_wheel.read() {}
        return;
    };
    let rect = ui_node_rect(node, transform);
    if !cursor_in_rect(cursor, rect) {
        for _ in mouse_wheel.read() {}
        return;
    }

    let range = (node.content_size.y - node.size.y).max(0.0) * node.inverse_scale_factor;
    for event in mouse_wheel.read() {
        let dy = match event.unit {
            MouseScrollUnit::Line => event.y * SCROLL_LINE_PX,
            MouseScrollUnit::Pixel => event.y,
        };
        scroll.y = (scroll.y - dy).clamp(0.0, range);
    }
}

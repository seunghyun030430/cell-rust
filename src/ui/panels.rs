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
use super::neural::{HUD_BH, HUD_BW, NeuralHud, NeuralHudSlot};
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
pub(super) struct CellPreviewBody;

#[derive(Component)]
pub(super) struct CellPreviewFront;

/// 몸체 뒤에 깔리는 드롭 섀도(입체감)
#[derive(Component)]
pub(super) struct CellPreviewShadow;

/// 몸체 좌상단 스페큘러 하이라이트(구체처럼 보이게)
#[derive(Component)]
pub(super) struct CellPreviewHighlight;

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
                ))
                .with_children(|preview| {
                    // 스폰 순서 = z순서(뒤→앞): 그림자 → 몸체 → 하이라이트 → 전방 표식
                    preview.spawn((
                        CellPreviewShadow,
                        Node {
                            position_type: PositionType::Absolute,
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.35)),
                        Visibility::Hidden,
                    ));
                    preview.spawn((
                        CellPreviewBody,
                        Node {
                            position_type: PositionType::Absolute,
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(Color::NONE),
                        Visibility::Hidden,
                    ));
                    preview.spawn((
                        CellPreviewHighlight,
                        Node {
                            position_type: PositionType::Absolute,
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.22)),
                        Visibility::Hidden,
                    ));
                    preview.spawn((
                        CellPreviewFront,
                        Node {
                            position_type: PositionType::Absolute,
                            width: Val::Px(8.0),
                            height: Val::Px(8.0),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(Color::srgb(1.0, 0.95, 0.35)),
                        Visibility::Hidden,
                    ));
                });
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

#[allow(clippy::type_complexity)]
pub(super) fn update_cell_preview_nodes(
    selection: Res<Selection>,
    time: Res<Time>,
    cells: Query<(&Dna, &Cell)>,
    mut body: Query<(&mut Node, &mut BackgroundColor, &mut Visibility), With<CellPreviewBody>>,
    mut front: Query<
        (&mut Node, &mut Visibility),
        (With<CellPreviewFront>, Without<CellPreviewBody>),
    >,
    mut shadow: Query<
        (&mut Node, &mut Visibility),
        (
            With<CellPreviewShadow>,
            Without<CellPreviewBody>,
            Without<CellPreviewFront>,
        ),
    >,
    mut highlight: Query<
        (&mut Node, &mut Visibility),
        (
            With<CellPreviewHighlight>,
            Without<CellPreviewBody>,
            Without<CellPreviewFront>,
            Without<CellPreviewShadow>,
        ),
    >,
) {
    let Ok((mut body_node, mut body_bg, mut body_vis)) = body.single_mut() else {
        return;
    };
    let Ok((mut front_node, mut front_vis)) = front.single_mut() else {
        return;
    };
    let Ok((mut shadow_node, mut shadow_vis)) = shadow.single_mut() else {
        return;
    };
    let Ok((mut hi_node, mut hi_vis)) = highlight.single_mut() else {
        return;
    };

    let visible = selection.0.and_then(|e| cells.get(e).ok());
    let Some((dna, cell)) = visible else {
        *body_vis = Visibility::Hidden;
        *front_vis = Visibility::Hidden;
        *shadow_vis = Visibility::Hidden;
        *hi_vis = Visibility::Hidden;
        return;
    };

    let diameter = (44.0 + 64.0 * (cell.radius(dna) / 1.6).clamp(0.0, 1.0))
        .min(PREVIEW_H * 0.72)
        .min(PREVIEW_W * 0.56);
    let center = Vec2::new(PREVIEW_W * 0.5, PREVIEW_H * 0.5 + 4.0);

    // 드롭 섀도: 몸체와 같은 크기, 우하단으로 살짝 밀어 입체감을 준다
    shadow_node.left = Val::Px(center.x - diameter * 0.5 + 4.0);
    shadow_node.top = Val::Px(center.y - diameter * 0.5 + 6.0);
    shadow_node.width = Val::Px(diameter);
    shadow_node.height = Val::Px(diameter);
    *shadow_vis = Visibility::Visible;

    body_node.left = Val::Px(center.x - diameter * 0.5);
    body_node.top = Val::Px(center.y - diameter * 0.5);
    body_node.width = Val::Px(diameter);
    body_node.height = Val::Px(diameter);
    *body_bg = BackgroundColor(dna.color());
    *body_vis = Visibility::Visible;

    // 좌상단 스페큘러 하이라이트: 광원을 암시해 구체처럼 보이게
    let hi_d = diameter * 0.42;
    hi_node.left = Val::Px(center.x - diameter * 0.20 - hi_d * 0.5);
    hi_node.top = Val::Px(center.y - diameter * 0.22 - hi_d * 0.5);
    hi_node.width = Val::Px(hi_d);
    hi_node.height = Val::Px(hi_d);
    *hi_vis = Visibility::Visible;

    let angle = time.elapsed_secs() * 0.45;
    let r = diameter * 0.34;
    let dot = Vec2::new(angle.sin() * r, -angle.cos() * r);
    front_node.left = Val::Px(center.x + dot.x - 4.0);
    front_node.top = Val::Px(center.y + dot.y - 4.0);
    *front_vis = Visibility::Visible;
}

pub(super) fn draw_cell_preview(
    state: Res<CellListState>,
    selection: Res<Selection>,
    time: Res<Time>,
    window: Single<&Window>,
    cells: Query<(&Dna, &Cell)>,
    slot: Query<(&ComputedNode, &UiGlobalTransform), With<CellPreviewSlot>>,
    panel: Query<(&ComputedNode, &UiGlobalTransform), With<RightPanelScroll>>,
    mut gizmos: Gizmos<NeuralHud>,
) {
    if state.view != CellDetailView::Detail {
        return;
    }
    let Some(entity) = selection.0 else { return };
    let Ok((dna, cell)) = cells.get(entity) else {
        return;
    };
    let Some(rect) = preview_rect(&slot, &panel) else {
        return;
    };

    let (w, h) = (window.width(), window.height());
    let to_world = |p: Vec2| Vec2::new(p.x - w * 0.5, h * 0.5 - p.y);
    let center = Vec2::new(
        (rect.min.x + rect.max.x) * 0.5,
        (rect.min.y + rect.max.y) * 0.5 + 4.0,
    );
    let radius_px = (22.0 + 32.0 * (cell.radius(dna) / 1.6).clamp(0.0, 1.0))
        .min(rect.height() * 0.35)
        .min(rect.width() * 0.28);
    let rot = Quat::from_rotation_y(time.elapsed_secs() * 0.45)
        * Quat::from_rotation_x(0.35)
        * Quat::from_rotation_z(0.15);

    let frame = Color::srgba(0.45, 0.75, 0.9, 0.45);
    for k in 0..4 {
        let corners = [
            Vec2::new(rect.min.x, rect.min.y),
            Vec2::new(rect.max.x, rect.min.y),
            Vec2::new(rect.max.x, rect.max.y),
            Vec2::new(rect.min.x, rect.max.y),
        ];
        gizmos.line_2d(to_world(corners[k]), to_world(corners[(k + 1) % 4]), frame);
    }

    let body = dna.color();
    gizmos.circle_2d(
        Isometry2d::new(to_world(center), Rot2::default()),
        radius_px,
        body,
    );
    gizmos.circle_2d(
        Isometry2d::new(to_world(center), Rot2::default()),
        radius_px * 0.72,
        Color::srgba(1.0, 1.0, 1.0, 0.12),
    );

    let front = rot * Vec3::Z;
    let front_p = project_preview(front.normalize_or(Vec3::Z), center, radius_px);
    gizmos.line_2d(
        to_world(center),
        to_world(front_p),
        Color::srgba(1.0, 0.95, 0.35, 0.75),
    );

    if dna.teeth > 0.2 {
        let n = (1.0 + 5.0 * dna.teeth) as usize;
        for i in 0..n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            let local =
                (Vec3::Z * 0.82 + (Vec3::X * a.cos() + Vec3::Y * a.sin()) * 0.35).normalize();
            let dir = rot * local;
            if dir.z < -0.15 {
                continue;
            }
            let base = project_preview(dir, center, radius_px * 0.92);
            let tip = project_preview(dir, center, radius_px * (1.1 + 0.28 * dna.teeth));
            gizmos.line_2d(
                to_world(base),
                to_world(tip),
                Color::srgba(0.95, 0.95, 0.88, 0.9),
            );
        }
    }

    for c in &dna.cilia {
        let pos = rot * c.pos.normalize_or(Vec3::Z);
        let fwd = rot * c.fwd.normalize_or(Vec3::Z);
        let trans = rot * c.trans.normalize_or(Vec3::X);
        let root = project_preview(pos, center, radius_px);
        let fwd_tip = project_preview(pos + fwd * (0.22 + 0.35 * c.power), center, radius_px);
        let trans_tip = project_preview(pos + trans * (0.14 + 0.24 * c.power), center, radius_px);
        let alpha = if pos.z >= 0.0 { 0.85 } else { 0.35 };
        gizmos.line_2d(
            to_world(root),
            to_world(fwd_tip),
            Color::srgba(0.35, 0.95, 1.0, alpha),
        );
        gizmos.line_2d(
            to_world(root),
            to_world(trans_tip),
            Color::srgba(0.75, 0.55, 1.0, alpha * 0.8),
        );
        gizmos.circle_2d(
            Isometry2d::new(to_world(root), Rot2::default()),
            (2.0 + 2.0 * c.power).min(4.0),
            Color::srgba(0.85, 1.0, 1.0, alpha),
        );
    }
}

// 우측 패널 슬롯/스크롤 크기.
const PREVIEW_W: f32 = 212.0;
const PREVIEW_H: f32 = 138.0;
const SCROLL_LINE_PX: f32 = 21.0;
const CELL_LIST_LIMIT: usize = 24;

fn preview_rect(
    slot: &Query<(&ComputedNode, &UiGlobalTransform), With<CellPreviewSlot>>,
    _panel: &Query<(&ComputedNode, &UiGlobalTransform), With<RightPanelScroll>>,
) -> Option<Rect> {
    let (slot_node, slot_transform) = slot.single().ok()?;
    Some(ui_node_rect(slot_node, slot_transform))
}

fn project_preview(v: Vec3, center: Vec2, scale: f32) -> Vec2 {
    center + Vec2::new(v.x, -v.y) * scale
}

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

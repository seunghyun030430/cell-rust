//! UI: 좌측 생태계 통계 패널, 우측 선택 개체 패널(상태/형질은 막대 그래프).
//! 좌클릭(제자리)으로 셀 선택, 좌클릭 드래그는 카메라 회전(camera.rs).
//! 선택한 유영성 개체는 우측 패널 아래에 신경망 발화 그래프가 표시된다.

use bevy::camera::visibility::RenderLayers;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;

/// 신경망 HUD 전용 기즈모 그룹. render_layers=1 로 두어 2D HUD 카메라에만 그려진다.
#[derive(Default, Reflect, GizmoConfigGroup)]
struct NeuralHud;

use crate::brain::{self, Brain, CORE_INPUTS, MAX_EYES, N_HIDDEN, N_OUTPUTS};
use crate::cell::Cell;
use crate::config::*;
use crate::dna::Dna;
use crate::senses::Snapshot;
use crate::stats::SimStats;

/// 현재 선택된 셀
#[derive(Resource, Default)]
pub struct Selection(pub Option<Entity>);

#[derive(Component)]
struct StatsText;

#[derive(Component)]
struct InfoText;

/// 신경망 HUD의 채워진 노드 원 (어느 층/번째 뉴런인지 표시)
#[derive(Component)]
struct NeuralNode {
    layer: u8,
    index: u8,
}

/// 노드 호버 설명 툴팁
#[derive(Component)]
struct NeuralTooltip;

/// 신경망 HUD 뒤에 까는 검은 반투명 배경 패널
#[derive(Component)]
struct NeuralBackdrop;

/// 막대 그래프의 채움 노드. 어떤 수치를 나타내는지 Metric 으로 식별한다.
#[derive(Component, Clone, Copy)]
struct BarFill(Metric);

/// 막대로 표시하는 0~1 수치들 (Avg* = 개체군 평균, Sel* = 선택 개체)
#[derive(Clone, Copy, PartialEq)]
enum Metric {
    AvgEnergy,
    AvgPhoto,
    AvgTeeth,
    AvgSucker,
    AvgEyes,
    AvgSmell,
    AvgCilia,
    AvgSpeed,
    AvgSize,
    SelEnergy,
    SelGrowth,
    SelSize,
    SelCilia,
    SelSpeed,
    SelDensity,
    SelPhoto,
    SelTeeth,
    SelSucker,
    SelEyes,
    SelSmell,
    SelTouch,
    SelTemp,
}

/// 수치 색 (형질 색 규약과 통일)
fn metric_color(m: Metric) -> Color {
    use Metric::*;
    match m {
        AvgEnergy | SelEnergy => Color::srgb(0.3, 0.85, 0.4),
        SelGrowth => Color::srgb(0.4, 0.85, 1.0),
        AvgPhoto | SelPhoto => Color::srgb(0.3, 0.85, 0.35),
        AvgTeeth | SelTeeth => Color::srgb(0.9, 0.3, 0.25),
        AvgSucker | SelSucker => Color::srgb(0.35, 0.45, 0.95),
        AvgEyes | SelEyes => Color::srgb(0.9, 0.85, 0.3),
        AvgSmell | SelSmell => Color::srgb(0.7, 0.4, 0.9),
        SelTouch => Color::srgb(0.6, 0.6, 0.65),
        AvgCilia | SelCilia => Color::srgb(0.3, 0.8, 0.75),
        AvgSpeed | SelSpeed => Color::srgb(0.95, 0.6, 0.3),
        AvgSize | SelSize => Color::srgb(0.85, 0.85, 0.9),
        SelDensity => Color::srgb(0.6, 0.45, 0.3),
        SelTemp => Color::srgb(0.9, 0.45, 0.6),
    }
}

/// 막대 길이 비율 (0~1). 선택 개체가 없으면 Sel* 는 0.
fn metric_value(m: Metric, stats: &SimStats, sel: Option<(&Dna, &Cell)>) -> f32 {
    use Metric::*;
    let v = match m {
        AvgEnergy => stats.avg_energy_ratio,
        AvgPhoto => stats.avg_photosynthesis,
        AvgTeeth => stats.avg_teeth,
        AvgSucker => stats.avg_sucker,
        AvgEyes => (stats.avg_eyes / MAX_EYES as f32).min(1.0),
        AvgSmell => stats.avg_smell,
        AvgCilia => stats.avg_cilia,
        AvgSpeed => stats.avg_speed,
        AvgSize => stats.avg_size,
        _ => {
            let Some((dna, cell)) = sel else { return 0.0 };
            match m {
                SelEnergy => cell.energy_ratio(),
                SelGrowth => cell.growth,
                SelSize => dna.size,
                SelCilia => dna.cilia,
                SelSpeed => dna.speed,
                SelDensity => dna.density,
                SelPhoto => dna.photosynthesis,
                SelTeeth => dna.teeth,
                SelSucker => dna.sucker,
                SelEyes => (dna.eye_count() as f32 / MAX_EYES as f32).min(1.0),
                SelSmell => dna.smell,
                SelTouch => dna.touch,
                SelTemp => dna.preferred_temp,
                _ => 0.0,
            }
        }
    };
    v.clamp(0.0, 1.0)
}

fn panel_node(left: bool, top_px: f32) -> Node {
    let mut node = Node {
        position_type: PositionType::Absolute,
        top: Val::Px(top_px),
        width: Val::Px(232.0),
        padding: UiRect::all(Val::Px(10.0)),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(3.0),
        ..default()
    };
    if left {
        node.left = Val::Px(10.0);
    } else {
        node.right = Val::Px(10.0);
    }
    node
}

fn setup_ui(mut commands: Commands) {
    let bg = || BackgroundColor(Color::srgba(0.0, 0.05, 0.1, 0.7));
    let header = TextColor(Color::srgb(0.55, 0.75, 0.9));

    // 좌측: 생태계 통계 (숫자) + 평균 형질 막대
    commands.spawn((panel_node(true, 10.0), bg())).with_children(|p| {
        p.spawn((
            Text::new("..."),
            TextFont { font_size: 13.0, ..default() },
            TextColor(Color::srgb(0.8, 0.95, 1.0)),
            StatsText,
        ));
        p.spawn((
            Text::new("avg traits (evolving)"),
            TextFont { font_size: 11.0, ..default() },
            header,
            Node { margin: UiRect::top(Val::Px(4.0)), ..default() },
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
    commands.spawn((panel_node(false, 10.0), bg())).with_children(|p| {
        p.spawn((
            Text::new("Click a cell to inspect"),
            TextFont { font_size: 13.0, ..default() },
            TextColor(Color::srgb(1.0, 0.95, 0.7)),
            InfoText,
        ));
        p.spawn((
            Text::new("state"),
            TextFont { font_size: 11.0, ..default() },
            header,
            Node { margin: UiRect::top(Val::Px(4.0)), ..default() },
        ));
        for (label, metric) in [
            ("energy", Metric::SelEnergy),
            ("growth", Metric::SelGrowth),
        ] {
            spawn_bar(p, label, metric);
        }
        p.spawn((
            Text::new("dna"),
            TextFont { font_size: 11.0, ..default() },
            header,
            Node { margin: UiRect::top(Val::Px(4.0)), ..default() },
        ));
        for (label, metric) in [
            ("size", Metric::SelSize),
            ("cilia", Metric::SelCilia),
            ("speed", Metric::SelSpeed),
            ("density", Metric::SelDensity),
            ("photo", Metric::SelPhoto),
            ("teeth", Metric::SelTeeth),
            ("sucker", Metric::SelSucker),
            ("eyes", Metric::SelEyes),
            ("smell", Metric::SelSmell),
            ("touch", Metric::SelTouch),
            ("temp", Metric::SelTemp),
        ] {
            spawn_bar(p, label, metric);
        }
    });

    // 하단: 조작법
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(10.0),
                bottom: Val::Px(10.0),
                padding: UiRect::all(Val::Px(8.0)),
                ..default()
            },
            bg(),
        ))
        .with_children(|p| {
            p.spawn((
                Text::new(
                    "LMB click=select, drag=rotate | scroll zoom | WASD move, R/F up/down | SPACE pause | 1-4 speed",
                ),
                TextFont { font_size: 12.0, ..default() },
                TextColor(Color::srgba(0.7, 0.8, 0.9, 0.9)),
            ));
        });
}

/// 라벨 + 트랙 + 채움막대 한 줄을 만든다
fn spawn_bar(parent: &mut ChildSpawnerCommands, label: &str, metric: Metric) {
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
                TextFont { font_size: 11.0, ..default() },
                TextColor(Color::srgb(0.7, 0.8, 0.85)),
                Node { width: Val::Px(52.0), ..default() },
            ));
            // 트랙 (배경) → 자식 채움막대
            row.spawn((
                Node { width: Val::Px(140.0), height: Val::Px(10.0), ..default() },
                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.12)),
            ))
            .with_children(|track| {
                track.spawn((
                    Node { width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() },
                    BackgroundColor(metric_color(metric)),
                    BarFill(metric),
                ));
            });
        });
}

/// 모든 막대의 채움 너비를 현재 수치로 갱신
fn update_bars(
    stats: Res<SimStats>,
    selection: Res<Selection>,
    cells: Query<(&Dna, &Cell)>,
    mut bars: Query<(&BarFill, &mut Node)>,
) {
    let sel = selection.0.and_then(|e| cells.get(e).ok());
    for (fill, mut node) in &mut bars {
        node.width = Val::Percent(metric_value(fill.0, &stats, sel) * 100.0);
    }
}

/// 좌측 통계 패널(숫자) 갱신
fn update_stats_text(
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

/// 좌클릭(제자리)으로 셀 선택. 드래그였으면 카메라 회전이므로 선택하지 않는다.
fn pick_cell(
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    mut drag: Local<f32>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera3d>>,
    cells: Query<(Entity, &Transform), With<Cell>>,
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

    let Some(cursor) = window.cursor_position() else { return };
    let (camera, camera_transform) = *camera;
    let Ok(ray) = camera.viewport_to_world(camera_transform, cursor) else { return };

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

/// 우측 패널(숫자) 갱신 + 사라진 개체 선택 해제
fn update_info_text(
    mut selection: ResMut<Selection>,
    cells: Query<(&Dna, &Cell, &Transform)>,
    mut text: Single<&mut Text, With<InfoText>>,
) {
    let Some(entity) = selection.0 else {
        text.0 = "Click a cell to inspect".into();
        return;
    };
    let Ok((dna, cell, transform)) = cells.get(entity) else {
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
         age {:.0}s  depth {:.0}m  light {:.2}\n\
         eyes {} (variable)\n\
         decision: attack {}  reproduce {}",
        cell.generation,
        motility,
        cell.age,
        -transform.translation.y,
        light_at(transform.translation.y),
        dna.eye_count(),
        on(cell.attack_intent),
        on(cell.reproduce_intent),
    );
}

/// 선택된 셀 주위에 노란 링 표시
fn highlight_selected(
    selection: Res<Selection>,
    cells: Query<&Transform, With<Cell>>,
    mut gizmos: Gizmos,
) {
    let Some(entity) = selection.0 else { return };
    let Ok(transform) = cells.get(entity) else { return };
    gizmos.sphere(
        Isometry3d::from_translation(transform.translation),
        transform.scale.x * 1.5,
        Color::srgb(1.0, 0.9, 0.2),
    );
}

// 신경망 HUD 박스 크기/여백 (화면 우하단, 위쪽 px 좌표계)
const HUD_BW: f32 = 380.0;
const HUD_BH: f32 = 300.0;
const HUD_MARGIN: f32 = 24.0;

/// 노드 중심을 화면 픽셀(좌상단 원점)로 반환. 입력 열의 개수(input_count)는 눈 수에 따라 변한다.
fn neural_node_px(layer: usize, i: usize, input_count: usize, w: f32, h: f32) -> Vec2 {
    let right = w - HUD_MARGIN;
    let left = right - HUD_BW;
    let bottom = h - HUD_MARGIN;
    let top = bottom - HUD_BH;
    let col_x = [left + 40.0, left + HUD_BW * 0.5, right - 40.0];
    let counts = [input_count, N_HIDDEN, N_OUTPUTS];
    let n = counts[layer];
    let cy = if n <= 1 {
        (top + bottom) * 0.5
    } else {
        top + 26.0 + (HUD_BH - 52.0) * (i as f32 / (n - 1) as f32)
    };
    Vec2::new(col_x[layer], cy)
}

fn activation_of(brain: &Brain, layer: usize, index: usize) -> f32 {
    match layer {
        0 => brain.input.get(index).copied().unwrap_or(0.0),
        1 => brain.hidden[index],
        _ => brain.output[index],
    }
}

/// 노드 호버 툴팁에 띄울 설명 (눈은 가변이라 번호로)
fn node_label(layer: usize, index: usize) -> String {
    const CORE: [&str; CORE_INPUTS] = [
        "energy 에너지", "growth 성장", "depth 깊이", "light 빛", "temp 수온",
        "speed 이동속도", "smell prey 후각:먹이", "smell threat 후각:천적", "touch 촉각",
    ];
    match layer {
        0 if index < CORE_INPUTS => CORE[index].to_string(),
        0 => format!("eye {} 눈", index - CORE_INPUTS),
        1 => "hidden 은닉뉴런".to_string(),
        _ => ["swim X 유영", "swim Y 유영", "swim Z 유영", "attack 공격의지", "reproduce 번식의지"]
            [index]
            .to_string(),
    }
}

/// 선택된 (유영성) 개체의 신경망 **연결선과 프레임**을 화면 우하단 HUD에 그린다.
/// 노드 자체는 채워진 UI 원으로 따로 그린다(update_neural_ui). 전용 2D 카메라(레이어 1)에
/// 그려져 3D 카메라 회전/줌과 무관하게 화면에 고정된다.
fn draw_neural_net(
    selection: Res<Selection>,
    window: Single<&Window>,
    cells: Query<(&Dna, &Brain), With<Cell>>,
    mut gizmos: Gizmos<NeuralHud>,
) {
    let Some(entity) = selection.0 else { return };
    let Ok((dna, brain)) = cells.get(entity) else { return };
    if dna.is_sessile() {
        return; // 정착성 개체는 신경망이 없다
    }
    let (w, h) = (window.width(), window.height());
    let to_world = |p: Vec2| Vec2::new(p.x - w * 0.5, h * 0.5 - p.y);
    let n_eyes = dna.eyes.len();
    let n_in = CORE_INPUTS + n_eyes;
    let stride = brain::w1_stride(n_eyes);

    // 프레임
    let right = w - HUD_MARGIN;
    let left = right - HUD_BW;
    let bottom = h - HUD_MARGIN;
    let top = bottom - HUD_BH;
    let corners = [
        Vec2::new(left, top),
        Vec2::new(right, top),
        Vec2::new(right, bottom),
        Vec2::new(left, bottom),
    ];
    let frame = Color::srgba(0.5, 0.8, 1.0, 0.55);
    for k in 0..4 {
        gizmos.line_2d(to_world(corners[k]), to_world(corners[(k + 1) % 4]), frame);
    }

    let (w1, w2) = (&dna.brain.w1, &dna.brain.w2);
    // 연결선: 입력 → 은닉
    for hh in 0..N_HIDDEN {
        let hp = to_world(neural_node_px(1, hh, n_in, w, h));
        for i in 0..n_in {
            gizmos.line_2d(
                to_world(neural_node_px(0, i, n_in, w, h)),
                hp,
                conn_color(w1[hh * stride + i] * brain.input[i]),
            );
        }
    }
    // 연결선: 은닉 → 출력
    for o in 0..N_OUTPUTS {
        let op = to_world(neural_node_px(2, o, n_in, w, h));
        for hh in 0..N_HIDDEN {
            gizmos.line_2d(
                to_world(neural_node_px(1, hh, n_in, w, h)),
                op,
                conn_color(w2[o * N_HIDDEN + hh] * brain.hidden[hh]),
            );
        }
    }
}

/// 신경망 노드(채워진 원)와 툴팁 UI 엔티티를 미리 만들어 둔다 (평소엔 숨김)
fn setup_neural_ui(mut commands: Commands) {
    // 배경 패널을 먼저 만든다(노드보다 뒤로 깔리도록 음수 z) — 검은 반투명
    commands.spawn((
        NeuralBackdrop,
        Node {
            position_type: PositionType::Absolute,
            border_radius: BorderRadius::all(Val::Px(8.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
        bevy::ui::GlobalZIndex(-10),
        Visibility::Hidden,
    ));
    // 입력 노드는 최대치(코어 + 최대 눈 수)만큼 미리 만들어 두고, 눈 수에 맞춰 보여준다
    for (layer, n) in [(0u8, CORE_INPUTS + MAX_EYES), (1, N_HIDDEN), (2, N_OUTPUTS)] {
        for i in 0..n {
            commands.spawn((
                NeuralNode { layer, index: i as u8 },
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Px(10.0),
                    height: Val::Px(10.0),
                    border_radius: BorderRadius::MAX, // 정사각형 → 원
                    ..default()
                },
                BackgroundColor(Color::NONE),
                Visibility::Hidden,
            ));
        }
    }
    // 호버 툴팁
    commands.spawn((
        NeuralTooltip,
        Node {
            position_type: PositionType::Absolute,
            padding: UiRect::all(Val::Px(4.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.05, 0.1, 0.92)),
        Text::new(""),
        TextFont { font_size: 12.0, ..default() },
        TextColor(Color::srgb(0.85, 0.95, 1.0)),
        Visibility::Hidden,
    ));
}

/// 채워진 노드 원의 위치·크기·색을 갱신하고, 마우스 호버 시 설명 툴팁을 띄운다
fn update_neural_ui(
    window: Single<&Window>,
    selection: Res<Selection>,
    cells: Query<(&Dna, &Brain)>,
    mut nodes: Query<(&NeuralNode, &mut Node, &mut BackgroundColor, &mut Visibility), Without<NeuralTooltip>>,
    mut tooltip: Query<
        (&mut Node, &mut Text, &mut Visibility),
        (With<NeuralTooltip>, Without<NeuralNode>),
    >,
    mut backdrop: Query<
        (&mut Node, &mut Visibility),
        (With<NeuralBackdrop>, Without<NeuralNode>, Without<NeuralTooltip>),
    >,
) {
    let active = selection
        .0
        .and_then(|e| cells.get(e).ok())
        .filter(|(dna, _)| !dna.is_sessile());

    let Some((dna, brain)) = active else {
        for (_, _, _, mut vis) in nodes.iter_mut() {
            *vis = Visibility::Hidden;
        }
        if let Ok((_, _, mut tvis)) = tooltip.single_mut() {
            *tvis = Visibility::Hidden;
        }
        if let Ok((_, mut bvis)) = backdrop.single_mut() {
            *bvis = Visibility::Hidden;
        }
        return;
    };

    let (w, h) = (window.width(), window.height());

    // 배경 패널을 그래프 박스보다 약간 크게 깔아 둔다
    if let Ok((mut bnode, mut bvis)) = backdrop.single_mut() {
        let pad = 8.0;
        bnode.left = Val::Px(w - HUD_MARGIN - HUD_BW - pad);
        bnode.top = Val::Px(h - HUD_MARGIN - HUD_BH - pad);
        bnode.width = Val::Px(HUD_BW + 2.0 * pad);
        bnode.height = Val::Px(HUD_BH + 2.0 * pad);
        *bvis = Visibility::Visible;
    }
    let cursor = window.cursor_position();
    let mut hovered: Option<(usize, usize)> = None;
    let n_in = CORE_INPUTS + dna.eyes.len();

    for (node, mut style, mut bg, mut vis) in nodes.iter_mut() {
        let (layer, index) = (node.layer as usize, node.index as usize);
        // 입력 열에서 이 개체의 입력 수를 넘는 노드(없는 눈)는 숨긴다 → 눈 개수만큼만 보인다
        if layer == 0 && index >= n_in {
            *vis = Visibility::Hidden;
            continue;
        }
        let center = neural_node_px(layer, index, n_in, w, h);
        let a = activation_of(brain, layer, index);
        let d = 10.0 + 12.0 * a.abs().min(1.0);
        style.left = Val::Px(center.x - d * 0.5);
        style.top = Val::Px(center.y - d * 0.5);
        style.width = Val::Px(d);
        style.height = Val::Px(d);
        *bg = BackgroundColor(act_color(a));
        *vis = Visibility::Visible;

        if let Some(c) = cursor {
            if c.distance(center) <= (d * 0.5).max(8.0) {
                hovered = Some((layer, index));
            }
        }
    }

    if let Ok((mut tnode, mut ttext, mut tvis)) = tooltip.single_mut() {
        match (hovered, cursor) {
            (Some((layer, index)), Some(c)) => {
                ttext.0 = format!("{}  ({:+.2})", node_label(layer, index), activation_of(brain, layer, index));
                tnode.left = Val::Px(c.x + 14.0);
                tnode.top = Val::Px(c.y + 14.0);
                *tvis = Visibility::Visible;
            }
            _ => *tvis = Visibility::Hidden,
        }
    }
}

/// 신경망 HUD를 그릴 2D 카메라 (3D 위에 겹쳐 그림, 레이어 1만 렌더)
fn setup_hud_camera(mut commands: Commands) {
    commands.spawn((
        Camera2d,
        Camera {
            order: 1,
            clear_color: ClearColorConfig::None,
            ..default()
        },
        RenderLayers::layer(1),
    ));
}

/// 신경망 HUD 기즈모를 레이어 1에만 그리도록 설정 (3D 월드 기즈모와 분리)
fn config_hud_gizmos(mut store: ResMut<GizmoConfigStore>) {
    let (config, _) = store.config_mut::<NeuralHud>();
    config.render_layers = RenderLayers::layer(1);
    config.line.width = 2.0;
}

/// 디버그: 선택한 셀의 **눈**(전방 원뿔, 발현된 것만)과 후각(전방위 링)을 그리고,
/// 실제로 감지하는 대상에 선을 긋는다(초록=먹이, 빨강=천적).
fn draw_vision_debug(
    selection: Res<Selection>,
    cells: Query<(Entity, &Transform, &Dna, &Cell)>,
    mut gizmos: Gizmos,
) {
    let Some(sel) = selection.0 else { return };
    let Ok((_, sel_t, sel_dna, sel_cell)) = cells.get(sel) else { return };
    let me = Snapshot::capture(sel, sel_t, sel_dna, sel_cell);
    let light = light_at(me.pos.y);
    let rotation = sel_t.rotation;
    let smell_r = sel_dna.smell * SMELL_RANGE;

    // 후각: 무방향 링(수평면 원)으로 표시
    if smell_r > 0.3 {
        gizmos.circle(
            Isometry3d::new(me.pos, Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
            smell_r,
            Color::srgba(0.85, 0.4, 0.95, 0.35),
        );
    }

    // 눈: 임의 방향 눈마다 전방 원뿔을 그린다 (중심선 + 테두리 광선 + 끝 원)
    let half_angle = EYE_CONE_COS.acos();
    let mut max_eye_r = 0.0f32;
    let eye_world: Vec<(Vec3, f32)> = sel_dna
        .eyes
        .iter()
        .map(|eye| ((rotation * eye.dir).normalize_or(Vec3::Z), eye.acuity * VISION_RANGE * light))
        .collect();
    for &(dir, range) in &eye_world {
        if range < 0.5 {
            continue; // 빛이 없으면 못 본다
        }
        max_eye_r = max_eye_r.max(range);
        let tip = me.pos + dir * range;
        let eye_col = Color::srgba(0.3, 0.8, 1.0, 0.6);
        gizmos.line(me.pos, tip, eye_col); // 중심선(시선)
        let basis = if dir.abs_diff_eq(Vec3::Y, 0.01) { Vec3::X } else { Vec3::Y };
        let u = dir.cross(basis).normalize();
        let v = dir.cross(u);
        let spread = half_angle.tan() * range;
        for k in 0..4 {
            let a = k as f32 * std::f32::consts::FRAC_PI_2;
            let rim = tip + (u * a.cos() + v * a.sin()) * spread;
            gizmos.line(me.pos, rim, Color::srgba(0.3, 0.8, 1.0, 0.25));
        }
        gizmos.circle(Isometry3d::new(tip, Quat::from_rotation_arc(Vec3::Z, dir)), spread, eye_col);
    }

    // 실제 감지 대상에 선을 긋는다 (눈 원뿔 또는 후각 범위 안)
    let scan = max_eye_r.max(smell_r);
    for (e, t, dna, cell) in cells.iter() {
        if e == sel || !cell.alive {
            continue;
        }
        let other = Snapshot::capture(e, t, dna, cell);
        let offset = other.pos - me.pos;
        let dist = offset.length();
        if dist <= f32::EPSILON || dist > scan {
            continue;
        }
        let dir = offset / dist;
        let seen = eye_world
            .iter()
            .any(|&(edir, range)| dist <= range && dir.dot(edir) >= EYE_CONE_COS);
        let smelled = dist <= smell_r;
        if !seen && !smelled {
            continue;
        }
        let color = if me.can_eat(&other) || me.can_suck(&other) {
            Color::srgba(0.3, 1.0, 0.4, if seen { 0.8 } else { 0.3 }) // 먹이=초록
        } else if other.can_eat(&me) {
            Color::srgba(1.0, 0.3, 0.3, if seen { 0.8 } else { 0.3 }) // 천적=빨강
        } else {
            continue;
        };
        gizmos.line(me.pos, other.pos, color);
    }
}

/// 활성값 → 색 (양수=주황, 음수=파랑, 밝을수록 강함)
fn act_color(a: f32) -> Color {
    let m = a.clamp(-1.0, 1.0);
    if m >= 0.0 {
        Color::srgb(0.2 + 0.8 * m, 0.2 + 0.4 * m, 0.1)
    } else {
        let n = -m;
        Color::srgb(0.1, 0.2 + 0.3 * n, 0.3 + 0.7 * n)
    }
}

/// (가중치 × 입력) → 연결선 색 (양수=주황, 음수=파랑, 셀수록 진함)
fn conn_color(flow: f32) -> Color {
    let m = flow.abs().clamp(0.0, 1.0);
    let a = 0.04 + 0.6 * m;
    if flow >= 0.0 {
        Color::srgba(1.0, 0.55, 0.1, a)
    } else {
        Color::srgba(0.25, 0.55, 1.0, a)
    }
}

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
            .init_gizmo_group::<NeuralHud>()
            .add_systems(
                Startup,
                (setup_ui, setup_hud_camera, config_hud_gizmos, setup_neural_ui),
            )
            .add_systems(
                Update,
                (
                    time_controls,
                    pick_cell,
                    update_stats_text,
                    update_info_text,
                    update_bars,
                    highlight_selected,
                    draw_vision_debug,
                    draw_neural_net,
                    update_neural_ui,
                )
                    .in_set(SimSet::Ui),
            );
    }
}

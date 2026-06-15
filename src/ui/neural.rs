use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;

use crate::brain::{
    self, input_count, Brain, CORE_INPUTS, EYE_CHANNELS, FIXED_OUTPUTS, MAX_EYES, N_HIDDEN,
};
use crate::cell::Cell;
use crate::config::MAX_CILIA;
use crate::dna::Dna;

use super::Selection;
use super::hit::{rects_overlap, ui_node_rect};
use super::panels::{CellDetailView, CellListState, RightPanelScroll};
use super::theme;

/// 신경망 HUD 전용 기즈모 그룹. render_layers=1 로 두어 2D HUD 카메라에만 그려진다.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub(super) struct NeuralHud;

/// 신경망 HUD의 채워진 노드 원 (어느 층/번째 뉴런인지 표시)
#[derive(Component)]
pub(super) struct NeuralNode {
    layer: u8,
    index: u8,
}

/// 노드 호버 설명 툴팁
#[derive(Component)]
pub(super) struct NeuralTooltip;

/// 신경망 HUD 뒤에 까는 검은 반투명 배경 패널
#[derive(Component)]
pub(super) struct NeuralBackdrop;

#[derive(Component)]
pub(super) struct NeuralHudSlot;

// 신경망 HUD 슬롯 크기. 우측 패널 안쪽 폭에 맞춰 작은 화면에서도 같은 흐름으로 스크롤된다.
pub(super) const HUD_BW: f32 = 212.0;
pub(super) const HUD_BH: f32 = 220.0;
const HUD_PAD_X: f32 = 28.0;
const HUD_PAD_Y: f32 = 22.0;

/// 신경망 슬롯은 **유영성 셀이 선택됐고 detail 뷰일 때만** 자리를 차지한다(펼침).
/// 그 외엔 접어서(Display::None) 빈 공간이 상태창을 비어 보이게 만들지 않게 한다.
pub(super) fn update_neural_slot_display(
    state: Res<CellListState>,
    selection: Res<Selection>,
    cells: Query<&Dna>,
    mut slot: Query<&mut Node, With<NeuralHudSlot>>,
) {
    let show = state.view == CellDetailView::Detail
        && selection
            .0
            .and_then(|e| cells.get(e).ok())
            .map(|dna| !dna.is_sessile())
            .unwrap_or(false);
    for mut node in &mut slot {
        node.display = if show { Display::Flex } else { Display::None };
    }
}

fn neural_hud_rect(
    slot: &Query<(&ComputedNode, &UiGlobalTransform), With<NeuralHudSlot>>,
    panel: &Query<(&ComputedNode, &UiGlobalTransform), With<RightPanelScroll>>,
) -> Option<Rect> {
    let (slot_node, slot_transform) = slot.single().ok()?;
    let (panel_node, panel_transform) = panel.single().ok()?;
    let slot_rect = ui_node_rect(slot_node, slot_transform);
    let panel_rect = ui_node_rect(panel_node, panel_transform);
    rects_overlap(slot_rect, panel_rect).then_some(slot_rect)
}

/// 노드 중심을 화면 픽셀(좌상단 원점)로 반환. 입력/출력 열 개수는 눈·섬모 수에 따라 변한다.
fn neural_node_px(layer: usize, i: usize, n_in: usize, n_out: usize, rect: Rect) -> Vec2 {
    let col_x = [
        rect.min.x + HUD_PAD_X,
        (rect.min.x + rect.max.x) * 0.5,
        rect.max.x - HUD_PAD_X,
    ];
    let counts = [n_in, N_HIDDEN, n_out];
    let n = counts[layer];
    let cy = if n <= 1 {
        (rect.min.y + rect.max.y) * 0.5
    } else {
        rect.min.y + HUD_PAD_Y + (rect.height() - HUD_PAD_Y * 2.0) * (i as f32 / (n - 1) as f32)
    };
    Vec2::new(col_x[layer], cy)
}

fn activation_of(brain: &Brain, layer: usize, index: usize) -> f32 {
    match layer {
        0 => brain.input.get(index).copied().unwrap_or(0.0),
        1 => brain.hidden[index],
        _ => brain.output.get(index).copied().unwrap_or(0.0),
    }
}

/// 노드 호버 툴팁에 띄울 설명 (눈·섬모는 가변이라 번호로). n_out = 출력 노드 수.
fn node_label(layer: usize, index: usize, n_out: usize) -> String {
    const CORE: [&str; CORE_INPUTS] = [
        "energy 에너지",
        "growth 성장",
        "depth 깊이",
        "light 빛",
        "temp 수온",
        "speed 이동속도",
        "smell 후각:근접",
        "touch 촉각",
        "angvel 각속도",
        "heading 전방기울기",
    ];
    match layer {
        0 if index < CORE_INPUTS => CORE[index].to_string(),
        0 => {
            // 눈마다 RGB 3채널 (R=이빨, G=광합성, B=빨판)
            let off = index - CORE_INPUTS;
            let ch = ["R(이빨)", "G(광합)", "B(빨판)"][off % EYE_CHANNELS];
            format!("eye {} {}", off / EYE_CHANNELS, ch)
        }
        1 => "hidden 은닉뉴런".to_string(),
        _ if index + 2 == n_out => "attack 공격의지".to_string(),
        _ if index + 1 == n_out => "reproduce 번식의지".to_string(),
        _ if index % 2 == 0 => format!("cilia {} fwd 전방추진", index / 2),
        _ => format!("cilia {} trans 횡추진", index / 2),
    }
}

/// 선택된 (유영성) 개체의 신경망 **연결선과 프레임**을 화면 우하단 HUD에 그린다.
/// 노드 자체는 채워진 UI 원으로 따로 그린다(update_neural_ui). 전용 2D 카메라(레이어 1)에
/// 그려져 3D 카메라 회전/줌과 무관하게 화면에 고정된다.
pub(super) fn draw_neural_net(
    state: Res<CellListState>,
    selection: Res<Selection>,
    window: Single<&Window>,
    cells: Query<(&Dna, &Brain), With<Cell>>,
    slot: Query<(&ComputedNode, &UiGlobalTransform), With<NeuralHudSlot>>,
    panel: Query<(&ComputedNode, &UiGlobalTransform), With<RightPanelScroll>>,
    mut gizmos: Gizmos<NeuralHud>,
) {
    if state.view != CellDetailView::Detail {
        return;
    }
    let Some(entity) = selection.0 else { return };
    let Ok((dna, brain)) = cells.get(entity) else {
        return;
    };
    if dna.is_sessile() {
        return; // 정착성 개체는 신경망이 없다
    }
    let (w, h) = (window.width(), window.height());
    let to_world = |p: Vec2| Vec2::new(p.x - w * 0.5, h * 0.5 - p.y);
    let Some(rect) = neural_hud_rect(&slot, &panel) else {
        return;
    };
    let n_eyes = dna.eyes.len();
    let n_in = input_count(n_eyes);
    let n_out = brain.output.len();
    let stride = brain::w1_stride(n_eyes);

    // 프레임
    let corners = [
        Vec2::new(rect.min.x, rect.min.y),
        Vec2::new(rect.max.x, rect.min.y),
        Vec2::new(rect.max.x, rect.max.y),
        Vec2::new(rect.min.x, rect.max.y),
    ];
    let frame = Color::srgba(0.5, 0.8, 1.0, 0.55);
    for k in 0..4 {
        gizmos.line_2d(to_world(corners[k]), to_world(corners[(k + 1) % 4]), frame);
    }

    // 입력→은닉은 유전 가중치(W1), 은닉→출력은 **생애 학습으로 변하는** 가소적 W2 를
    // 그린다 → 셀이 배우면 연결선이 실시간으로 변하는 게 보인다.
    let (w1, w2) = (&dna.brain.w1, &brain.w2);
    // 연결선: 입력 → 은닉
    for hh in 0..N_HIDDEN {
        let hp = to_world(neural_node_px(1, hh, n_in, n_out, rect));
        for i in 0..n_in {
            gizmos.line_2d(
                to_world(neural_node_px(0, i, n_in, n_out, rect)),
                hp,
                conn_color(w1[hh * stride + i], brain.input[i]),
            );
        }
    }
    // 연결선: 은닉 → 출력 (섬모마다 + 공격·번식)
    for o in 0..n_out {
        let op = to_world(neural_node_px(2, o, n_in, n_out, rect));
        for hh in 0..N_HIDDEN {
            gizmos.line_2d(
                to_world(neural_node_px(1, hh, n_in, n_out, rect)),
                op,
                conn_color(w2[o * N_HIDDEN + hh], brain.hidden[hh]),
            );
        }
    }
}

/// 신경망 노드(채워진 원)와 툴팁 UI 엔티티를 미리 만들어 둔다 (평소엔 숨김)
pub(super) fn setup_neural_ui(mut commands: Commands) {
    // 배경 패널을 먼저 만든다(노드보다 뒤로 깔리도록 음수 z) — 검은 반투명
    commands.spawn((
        NeuralBackdrop,
        Node {
            position_type: PositionType::Absolute,
            border_radius: BorderRadius::all(Val::Px(theme::PANEL_RADIUS)),
            ..default()
        },
        BackgroundColor(theme::PANEL_INSET_BG),
        bevy::ui::GlobalZIndex(-10),
        Visibility::Hidden,
    ));
    // 입력 노드는 최대치(코어 + 최대 눈 수)만큼 미리 만들어 두고, 눈 수에 맞춰 보여준다
    for (layer, n) in [
        (0u8, CORE_INPUTS + EYE_CHANNELS * MAX_EYES),
        (1, N_HIDDEN),
        (2, FIXED_OUTPUTS + MAX_CILIA * brain::MODES_PER_CILIUM),
    ] {
        for i in 0..n {
            commands.spawn((
                NeuralNode {
                    layer,
                    index: i as u8,
                },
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
    // 호버 툴팁 — 패널/노드보다 항상 위에 뜨도록 높은 z-index (없으면 패널 뒤로 가려짐)
    commands.spawn((
        NeuralTooltip,
        Node {
            position_type: PositionType::Absolute,
            padding: UiRect::all(Val::Px(4.0)),
            border_radius: BorderRadius::all(Val::Px(theme::TOOLTIP_RADIUS)),
            ..default()
        },
        BackgroundColor(theme::TOOLTIP_BG),
        bevy::ui::GlobalZIndex(100),
        Text::new(""),
        TextFont {
            font_size: 12.0,
            ..default()
        },
        TextColor(theme::TEXT_PRIMARY),
        Visibility::Hidden,
    ));
}

/// 채워진 노드 원의 위치·크기·색을 갱신하고, 마우스 호버 시 설명 툴팁을 띄운다
pub(super) fn update_neural_ui(
    state: Res<CellListState>,
    window: Single<&Window>,
    selection: Res<Selection>,
    cells: Query<(&Dna, &Brain)>,
    slot: Query<(&ComputedNode, &UiGlobalTransform), With<NeuralHudSlot>>,
    panel: Query<(&ComputedNode, &UiGlobalTransform), With<RightPanelScroll>>,
    mut nodes: Query<
        (
            &NeuralNode,
            &mut Node,
            &mut BackgroundColor,
            &mut Visibility,
        ),
        Without<NeuralTooltip>,
    >,
    mut tooltip: Query<
        (&mut Node, &mut Text, &mut Visibility),
        (With<NeuralTooltip>, Without<NeuralNode>),
    >,
    mut backdrop: Query<
        (&mut Node, &mut Visibility),
        (
            With<NeuralBackdrop>,
            Without<NeuralNode>,
            Without<NeuralTooltip>,
        ),
    >,
) {
    if state.view != CellDetailView::Detail {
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
    }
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

    let Some(rect) = neural_hud_rect(&slot, &panel) else {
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

    // 배경 패널을 그래프 박스보다 약간 크게 깔아 둔다
    if let Ok((mut bnode, mut bvis)) = backdrop.single_mut() {
        bnode.left = Val::Px(rect.min.x);
        bnode.top = Val::Px(rect.min.y);
        bnode.width = Val::Px(rect.width());
        bnode.height = Val::Px(rect.height());
        *bvis = Visibility::Visible;
    }
    let cursor = window.cursor_position();
    let mut hovered: Option<(usize, usize)> = None;
    let n_in = input_count(dna.eyes.len());
    let n_out = brain.output.len();

    for (node, mut style, mut bg, mut vis) in nodes.iter_mut() {
        let (layer, index) = (node.layer as usize, node.index as usize);
        // 이 개체의 실제 입력/출력 수를 넘는 노드(없는 눈·섬모)는 숨긴다
        if (layer == 0 && index >= n_in) || (layer == 2 && index >= n_out) {
            *vis = Visibility::Hidden;
            continue;
        }
        let center = neural_node_px(layer, index, n_in, n_out, rect);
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
                ttext.0 = format!(
                    "{}  ({:+.2})",
                    node_label(layer, index, n_out),
                    activation_of(brain, layer, index)
                );
                tnode.left = Val::Px(c.x + 14.0);
                tnode.top = Val::Px(c.y + 14.0);
                *tvis = Visibility::Visible;
            }
            _ => *tvis = Visibility::Hidden,
        }
    }
}

/// 신경망 HUD를 그릴 2D 카메라 (3D 위에 겹쳐 그림, 레이어 1만 렌더)
pub(super) fn setup_hud_camera(mut commands: Commands) {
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
pub(super) fn config_hud_gizmos(mut store: ResMut<GizmoConfigStore>) {
    let (config, _) = store.config_mut::<NeuralHud>();
    config.render_layers = RenderLayers::layer(1);
    config.line.width = 2.0;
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

/// 가중치 강도 → 색상(빨강→노랑→초록), 현재 활동량 → 밝기/투명도.
fn conn_color(weight: f32, pre_activation: f32) -> Color {
    const FULL_STRENGTH_WEIGHT: f32 = 4.0;
    let strength = (weight.abs() / FULL_STRENGTH_WEIGHT).clamp(0.0, 1.0);
    let activity = ((weight * pre_activation).abs() / FULL_STRENGTH_WEIGHT).clamp(0.0, 1.0);
    let [r, g, b] = strength_spectrum(strength);
    let brightness = 0.18 + 0.82 * activity;
    let alpha = 0.10 + 0.80 * activity;
    Color::srgba(r * brightness, g * brightness, b * brightness, alpha)
}

fn strength_spectrum(t: f32) -> [f32; 3] {
    const STOPS: [[f32; 3]; 3] = [
        [1.0, 0.05, 0.05], // weak: red
        [1.0, 0.7, 0.05],
        [0.15, 0.95, 0.15], // strong: green
    ];
    let scaled = t.clamp(0.0, 1.0) * (STOPS.len() - 1) as f32;
    let i = scaled.floor() as usize;
    let j = (i + 1).min(STOPS.len() - 1);
    let f = scaled - i as f32;
    [
        STOPS[i][0] + (STOPS[j][0] - STOPS[i][0]) * f,
        STOPS[i][1] + (STOPS[j][1] - STOPS[i][1]) * f,
        STOPS[i][2] + (STOPS[j][2] - STOPS[i][2]) * f,
    ]
}

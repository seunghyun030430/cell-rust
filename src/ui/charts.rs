//! 시계열 통계 차트: 인구수 등 주요 지표를 일정 간격으로 샘플링해 라인 그래프로 그린다.
//! 채널을 CHANNELS 에 한 줄 추가하면 샘플링·그래프·범례가 모두 따라 확장된다(확장형 최소구현).
//! 그리기는 신경망 HUD 와 같은 방식(전용 2D 카메라 레이어 + 슬롯/패널 overlap)을 재사용한다.

use bevy::prelude::*;
use std::collections::VecDeque;

use crate::stats::SimStats;

use super::hit::{rects_overlap, ui_node_rect};
use super::neural::NeuralHud;
use super::panels::{CellDetailView, CellListState, RightPanelScroll};

/// 보관할 최대 샘플 수(가로 픽셀 분해능). SAMPLE_INTERVAL 와 곱하면 표시 시간폭.
const HISTORY_LEN: usize = 180;
/// 샘플 간격(실시간 초). 일시정지·배속과 무관하게 벽시계 기준.
const SAMPLE_INTERVAL: f32 = 1.0;

/// 차트 슬롯 크기(우측 패널 안쪽 폭에 맞춤).
pub(super) const CHART_W: f32 = 212.0;
pub(super) const CHART_H: f32 = 150.0;

/// 그릴 시계열 채널 하나.
pub(super) struct Channel {
    pub label: &'static str,
    pub rgb: [f32; 3],
    /// true = 0~1 비율(독립 축), false = 개체수(개체수끼리 공유 축 → 구성비 보존)
    pub unit: bool,
    pub value: fn(&SimStats) -> f32,
}

/// **여기에 한 줄 추가하면 샘플링·그래프·범례가 모두 확장된다.**
/// 개체수(unit:false)는 공유 축, 비율(unit:true)은 0~1 독립 축으로 그려진다.
pub(super) const CHANNELS: &[Channel] = &[
    Channel { label: "pop", rgb: [0.92, 0.96, 1.0], unit: false, value: |s| s.population as f32 },
    Channel { label: "prod", rgb: [0.35, 0.85, 0.45], unit: false, value: |s| s.producers as f32 },
    Channel { label: "pred", rgb: [0.95, 0.40, 0.35], unit: false, value: |s| s.predators as f32 },
    Channel { label: "para", rgb: [0.80, 0.45, 0.95], unit: false, value: |s| s.parasites as f32 },
    Channel { label: "drift", rgb: [0.50, 0.70, 0.95], unit: false, value: |s| s.drifters as f32 },
    // 학습 능력의 진화: 세대가 지나며 평균 learn_rate 가 오르면 "학습형"이 선택되는 것
    Channel { label: "learn", rgb: [1.0, 0.82, 0.30], unit: true, value: |s| s.avg_learn_rate },
];

pub(super) fn channel_color(i: usize) -> Color {
    let [r, g, b] = CHANNELS[i].rgb;
    Color::srgb(r, g, b)
}

/// 채널별 샘플 링버퍼(CHANNELS 와 같은 순서·길이).
#[derive(Resource)]
pub(super) struct StatHistory {
    series: Vec<VecDeque<f32>>,
}

impl Default for StatHistory {
    fn default() -> Self {
        Self {
            series: CHANNELS
                .iter()
                .map(|_| VecDeque::with_capacity(HISTORY_LEN))
                .collect(),
        }
    }
}

/// 차트가 그려질 슬롯(우측 패널 안, stats 뷰에서만 펼침).
#[derive(Component)]
pub(super) struct StatsChartSlot;

/// 범례 한 줄(채널 i 의 라벨+현재값). 색은 channel_color(i) 로 고정.
#[derive(Component)]
pub(super) struct LegendLine(pub(super) usize);

/// SAMPLE_INTERVAL 마다 각 채널 현재값을 링버퍼에 적재(가득 차면 가장 오래된 것 제거).
pub(super) fn sample_history(
    time: Res<Time<Real>>,
    mut timer: Local<Option<Timer>>,
    stats: Res<SimStats>,
    mut hist: ResMut<StatHistory>,
) {
    let timer =
        timer.get_or_insert_with(|| Timer::from_seconds(SAMPLE_INTERVAL, TimerMode::Repeating));
    if !timer.tick(time.delta()).just_finished() {
        return;
    }
    for (buf, def) in hist.series.iter_mut().zip(CHANNELS) {
        if buf.len() == HISTORY_LEN {
            buf.pop_front();
        }
        buf.push_back((def.value)(&stats));
    }
}

fn chart_rect(
    slot: &Query<(&ComputedNode, &UiGlobalTransform), With<StatsChartSlot>>,
    panel: &Query<(&ComputedNode, &UiGlobalTransform), With<RightPanelScroll>>,
) -> Option<Rect> {
    let (slot_node, slot_tf) = slot.single().ok()?;
    let (panel_node, panel_tf) = panel.single().ok()?;
    let slot_rect = ui_node_rect(slot_node, slot_tf);
    let panel_rect = ui_node_rect(panel_node, panel_tf);
    rects_overlap(slot_rect, panel_rect).then_some(slot_rect)
}

/// stats 뷰일 때 차트 슬롯에 채널별 라인 그래프를 그린다.
/// 공유 y축(0~최댓값, 인구수가 합이라 보통 상한), x축은 오른쪽이 최신.
pub(super) fn draw_stat_charts(
    state: Res<CellListState>,
    hist: Res<StatHistory>,
    window: Single<&Window>,
    slot: Query<(&ComputedNode, &UiGlobalTransform), With<StatsChartSlot>>,
    panel: Query<(&ComputedNode, &UiGlobalTransform), With<RightPanelScroll>>,
    mut gizmos: Gizmos<NeuralHud>,
) {
    if state.view != CellDetailView::Stats {
        return;
    }
    let Some(rect) = chart_rect(&slot, &panel) else {
        return;
    };
    let (w, h) = (window.width(), window.height());
    let to_world = |p: Vec2| Vec2::new(p.x - w * 0.5, h * 0.5 - p.y);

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

    let pad = 6.0;
    let (x0, x1) = (rect.min.x + pad, rect.max.x - pad);
    let (y_top, y_bot) = (rect.min.y + pad, rect.max.y - pad);

    // 개체수 채널끼리는 공유 축(구성비 보존), 비율 채널은 0~1 독립 축.
    let mut count_max = 1.0f32;
    let mut max_len = 0usize;
    for (ch, buf) in CHANNELS.iter().zip(&hist.series) {
        max_len = max_len.max(buf.len());
        if !ch.unit {
            for &v in buf {
                count_max = count_max.max(v);
            }
        }
    }
    if max_len < 2 {
        return; // 아직 샘플이 부족하면 프레임만
    }
    let count_ref = count_max * 1.1;
    // 현재 샘플 수로 가로폭을 채운다(채널은 함께 샘플링돼 길이가 같다). 가득 차면
    // 자연스레 HISTORY_LEN 만큼의 슬라이딩 시간창이 된다. 오래된 게 왼쪽, 최신이 오른쪽.
    let denom = (max_len - 1).max(1) as f32;

    for (i, buf) in hist.series.iter().enumerate() {
        let len = buf.len();
        if len < 2 {
            continue;
        }
        let color = channel_color(i);
        let yref = if CHANNELS[i].unit { 1.0 } else { count_ref };
        let off = (max_len - len) as f32; // 더 늦게 추가된 채널은 오른쪽 정렬
        let pt = |j: usize, v: f32| {
            let x = x0 + (x1 - x0) * ((j as f32 + off) / denom);
            let y = y_bot - (y_bot - y_top) * (v / yref).clamp(0.0, 1.0);
            to_world(Vec2::new(x, y))
        };
        let mut prev = pt(0, buf[0]);
        for j in 1..len {
            let cur = pt(j, buf[j]);
            gizmos.line_2d(prev, cur, color);
            prev = cur;
        }
    }
}

/// 범례 각 줄에 채널 라벨+현재값을 채운다.
pub(super) fn update_stats_legend(hist: Res<StatHistory>, mut lines: Query<(&LegendLine, &mut Text)>) {
    for (line, mut text) in &mut lines {
        let ch = &CHANNELS[line.0];
        let latest = hist.series[line.0].back().copied().unwrap_or(0.0);
        // 비율 채널은 소수 2자리, 개체수는 정수
        text.0 = if ch.unit {
            format!("{:<5} {:.2}", ch.label, latest)
        } else {
            format!("{:<5} {:.0}", ch.label, latest)
        };
    }
}

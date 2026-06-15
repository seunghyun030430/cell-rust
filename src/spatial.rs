//! 공간 상호작용 인프라.
//! - [`SpatialGrid`]: 균일 격자 공간 해시(저수준 기하). 근접 쿼리를 O(n²) → O(n·k)로 줄인다.
//!   버킷을 풀(pool)로 재사용해, 프레임마다 다시 채워도 워밍업 후엔 힙 할당이 생기지 않는다.
//! - [`Snapshot`]: 상호작용 판정에 필요한 다른 셀의 요약(입 위치·크기, 깨무는 힘, 강도 등).
//! - [`SpatialIndex`]: 스냅샷 + 격자를 묶은 한 프레임 분량의 이웃 질의 뷰. 감각·충돌·포식·
//!   섭취가 **같은 추상**으로 이웃을 찾는다(질의 기준점은 `rebuild` 시 `key`로 고른다 — 몸/입).
//!
//! 재사용: 시스템마다 `Local<SpatialIndex>` 로 들고 매 프레임 [`rebuild`](SpatialIndex::rebuild)
//! 하면 스냅샷/키/격자 버퍼가 그대로 재사용돼, 예전처럼 매 프레임 새로 할당하지 않는다.
//!
//! 신선도 주의: 인덱스는 빌드 시점 위치의 스냅샷이다. 이동 단계(Move) 전후로 위치가
//! 바뀌므로 시스템은 **자기 단계에서** 인덱스를 만든다(senses=이동 전, collisions/eat=이동 후).

use bevy::platform::collections::HashMap; // foldhash 기반 — 작은 IVec3 키에 std SipHash보다 훨씬 빠름
use bevy::prelude::*;

use crate::cell::Cell;
use crate::dna::Dna;

/// 균일 격자 공간 해시. 셀 키 → 버킷 인덱스로 매핑하고, 버킷(항목 인덱스 목록)은 풀로 재사용한다.
/// [`reset`](Self::reset) 은 내용만 비우고 할당은 보존하므로 매 프레임 다시 채워도 무할당이다.
pub struct SpatialGrid {
    cell: f32,
    /// 셀 키 → `buckets` 안의 인덱스
    map: HashMap<IVec3, u32>,
    /// 재사용되는 버킷 저장소 (각 버킷 = 그 셀에 속한 항목 인덱스들)
    buckets: Vec<Vec<u32>>,
    /// 이번 프레임에 실제로 쓰는 버킷 수 (그 뒤는 비어 있는 여분 — 재사용 대기)
    live: usize,
}

impl Default for SpatialGrid {
    fn default() -> Self {
        Self::new(1.0)
    }
}

impl SpatialGrid {
    pub fn new(cell: f32) -> Self {
        Self {
            cell: cell.max(0.01),
            map: HashMap::default(),
            buckets: Vec::new(),
            live: 0,
        }
    }

    /// 셀 크기를 (재)설정하고 내용을 비운다. 맵 테이블과 버킷 Vec 할당은 보존한다.
    /// 직전 프레임에 쓴 버킷(`[..live]`)만 비우면 충분하다 — 그보다 높은 버킷은 이미 비어 있다.
    pub fn reset(&mut self, cell: f32) {
        self.cell = cell.max(0.01);
        self.map.clear();
        for b in &mut self.buckets[..self.live] {
            b.clear();
        }
        self.live = 0;
    }

    fn key(&self, p: Vec3) -> IVec3 {
        IVec3::new(
            (p.x / self.cell).floor() as i32,
            (p.y / self.cell).floor() as i32,
            (p.z / self.cell).floor() as i32,
        )
    }

    pub fn insert(&mut self, index: usize, pos: Vec3) {
        let key = self.key(pos);
        if let Some(&b) = self.map.get(&key) {
            self.buckets[b as usize].push(index as u32);
        } else {
            let b = self.live;
            if b == self.buckets.len() {
                self.buckets.push(Vec::new()); // 새 최고치일 때만 한 번 할당
            }
            self.buckets[b].push(index as u32); // reset 이 비워둔 버킷을 재사용
            self.map.insert(key, b as u32);
            self.live += 1;
        }
    }

    /// pos 주변 반경 radius 안에 들어올 수 있는 후보 인덱스를 콜백으로 전달.
    /// (격자 단위로 보수적으로 추리므로, 콜백 안에서 실제 거리 검사를 해야 한다)
    pub fn for_each_near(&self, pos: Vec3, radius: f32, mut f: impl FnMut(usize)) {
        let r = (radius / self.cell).ceil() as i32;
        let k = self.key(pos);
        for dx in -r..=r {
            for dy in -r..=r {
                for dz in -r..=r {
                    if let Some(&b) = self.map.get(&(k + IVec3::new(dx, dy, dz))) {
                        for &i in &self.buckets[b as usize] {
                            f(i as usize);
                        }
                    }
                }
            }
        }
    }

    /// `for_each_near` 의 상한 버전: **중심 버킷에서 바깥 링으로** 훑다가 누적 `max` 개를 보면 멈춘다.
    /// 고밀도 군집에서 셀당 비용을 O(max)로 묶어, 큰 반경 감각을 O(n·max)=O(n)으로 만든다.
    /// 가까운 이웃부터 보므로 가장 가까운 대상은 거의 항상 포함된다(지각 한계 근사).
    pub fn for_each_near_capped(
        &self,
        pos: Vec3,
        radius: f32,
        max: usize,
        mut f: impl FnMut(usize),
    ) {
        let r = (radius / self.cell).ceil() as i32;
        let k = self.key(pos);
        let mut count = 0usize;
        for ring in 0..=r {
            for dx in -ring..=ring {
                for dy in -ring..=ring {
                    for dz in -ring..=ring {
                        // 이번 링(체비셰프 거리 = ring)의 껍질 버킷만 — 가까운 순서 보장
                        if dx.abs().max(dy.abs()).max(dz.abs()) != ring {
                            continue;
                        }
                        if let Some(&b) = self.map.get(&(k + IVec3::new(dx, dy, dz))) {
                            for &i in &self.buckets[b as usize] {
                                f(i as usize);
                                count += 1;
                                if count >= max {
                                    return;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// 상호작용 판정에 필요한 다른 셀의 요약 정보 (입 위치·크기, 깨무는 힘, 몸 강도).
/// 감각/충돌/포식/섭취가 공유하는 단일 DTO — 매 시스템이 따로 튜플을 만들지 않는다.
#[derive(Clone, Copy)]
pub struct Snapshot {
    pub entity: Entity,
    pub pos: Vec3,
    pub radius: f32,
    /// 입의 월드 좌표 (몸-국소 방향 × 반지름)
    pub mouth_pos: Vec3,
    /// 입 접촉 여유
    pub mouth_reach: f32,
    /// 삼킬 수 있는 먹이 최대 반지름
    pub max_food_radius: f32,
    /// 깨무는 힘
    pub bite_force: f32,
    /// 몸 강도(armor)
    pub body_hardness: f32,
    /// 형질 색(R=이빨, G=광합성, B=강도) — 눈이 이 색을 보고 적/먹이를 판단한다
    pub color: Vec3,
}

impl Snapshot {
    pub fn capture(entity: Entity, transform: &Transform, dna: &Dna, cell: &Cell) -> Self {
        let radius = cell.radius(dna);
        let mouth_pos = transform.translation + (transform.rotation * dna.mouth_dir()) * radius;
        Self {
            entity,
            pos: transform.translation,
            radius,
            mouth_pos,
            // 입의 유효 섭취 반경: 몸 크기에 비례하는 전방 섭취 구역(뒤쪽은 닿지 않음)
            mouth_reach: crate::config::MOUTH_REACH + radius,
            max_food_radius: dna.max_food_radius(),
            bite_force: dna.bite_force(radius),
            body_hardness: dna.body_hardness(radius),
            color: dna.color_rgb(),
        }
    }

    /// 부숴 삼킬 수 있나(포식): 입 크기 ≥ 먹이, 깨무는 힘 ≥ 먹이 강도.
    /// (입이 없으면 max_food_radius=0 이라 자동으로 false)
    pub fn can_eat(&self, prey: &Snapshot) -> bool {
        prey.radius <= self.max_food_radius && self.bite_force >= prey.body_hardness
    }

    /// 내 입이 대상에 닿았나 (입 지점 기준 — 몸 아무데나가 아님)
    pub fn mouth_touches(&self, other: &Snapshot) -> bool {
        self.mouth_pos.distance(other.pos) <= other.radius + self.mouth_reach
    }
}

/// 살아있는 셀들의 [`Snapshot`] 을 지연 스트림으로 만든다. 모든 상호작용 시스템의 공통 1차 패스.
/// 호출부는 자기 쿼리 행을 `(Entity, &Transform, &Dna, &Cell)` 모양으로 넘긴다.
/// Vec 을 따로 만들지 않고 흘려보내, [`SpatialIndex::rebuild`] 가 자기 버퍼에 바로 채운다.
pub fn living_snapshots<'a>(
    rows: impl IntoIterator<Item = (Entity, &'a Transform, &'a Dna, &'a Cell)> + 'a,
) -> impl Iterator<Item = Snapshot> + 'a {
    rows.into_iter()
        .filter(|(_, _, _, cell)| cell.alive)
        .map(|(e, t, dna, cell)| Snapshot::capture(e, t, dna, cell))
}

/// 한 프레임 분량의 이웃 질의 뷰: 스냅샷 + 그 위에 깔린 균일 격자.
/// 격자 키(질의 기준점)는 [`rebuild`](Self::rebuild) 시 `key` 클로저로 고른다 —
/// 보통 몸 중심(`|s| s.pos`), 섭취 판정처럼 입 기준이면 `|s| s.mouth_pos`.
///
/// 시스템마다 `Local<SpatialIndex>` 로 보관하면 버퍼가 프레임 간 재사용된다.
#[derive(Default)]
pub struct SpatialIndex {
    snapshots: Vec<Snapshot>,
    grid: SpatialGrid,
}

impl SpatialIndex {
    /// 스냅샷 스트림을 받아(소비) 자기 버퍼를 비우고 다시 채운다 — 기존 할당을 재사용한다.
    /// `key` 가 각 스냅샷의 격자 기준점을 정한다(몸 `|s| s.pos`, 입 `|s| s.mouth_pos`).
    pub fn rebuild(
        &mut self,
        cell: f32,
        snapshots: impl IntoIterator<Item = Snapshot>,
        key: impl Fn(&Snapshot) -> Vec3,
    ) {
        self.snapshots.clear();
        self.snapshots.extend(snapshots);
        self.grid.reset(cell);
        for (i, s) in self.snapshots.iter().enumerate() {
            self.grid.insert(i, key(s));
        }
    }

    pub fn snapshots(&self) -> &[Snapshot] {
        &self.snapshots
    }

    /// `center` 주변 반경 `radius` 안에 들어올 수 있는 스냅샷을 콜백으로 전달.
    /// (격자는 보수적으로 추리므로 콜백 안에서 실제 거리/접촉 검사를 해야 한다)
    /// 셀마다 이걸로 자기 이웃을 독립 스캔하면 par_iter 로 병렬화할 수 있다.
    pub fn for_each_near(&self, center: Vec3, radius: f32, mut f: impl FnMut(&Snapshot)) {
        self.grid
            .for_each_near(center, radius, |i| f(&self.snapshots[i]));
    }

    /// 가까운 이웃 최대 `max` 개만 콜백 — 고밀도 군집에서 셀당 비용을 묶는다(감각 전용).
    pub fn for_each_near_capped(
        &self,
        center: Vec3,
        radius: f32,
        max: usize,
        mut f: impl FnMut(&Snapshot),
    ) {
        self.grid
            .for_each_near_capped(center, radius, max, |i| f(&self.snapshots[i]));
    }
}

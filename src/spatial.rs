//! 균일 격자 공간 해시. 근접 쿼리를 O(n²) → O(n·k)로 줄여 대규모 개체군에서도
//! 감각·포식·충돌 처리가 가능하게 한다. 매 프레임 필요한 시스템이 직접 만들어 쓴다.

use bevy::prelude::*;
use std::collections::HashMap;

pub struct SpatialGrid {
    cell: f32,
    map: HashMap<IVec3, Vec<u32>>,
}

impl SpatialGrid {
    pub fn new(cell: f32) -> Self {
        Self { cell: cell.max(0.01), map: HashMap::new() }
    }

    /// 위치들을 인덱스와 함께 격자에 적재
    pub fn from_positions(cell: f32, positions: impl Iterator<Item = Vec3>) -> Self {
        let mut grid = Self::new(cell);
        for (i, p) in positions.enumerate() {
            grid.insert(i, p);
        }
        grid
    }

    fn key(&self, p: Vec3) -> IVec3 {
        IVec3::new(
            (p.x / self.cell).floor() as i32,
            (p.y / self.cell).floor() as i32,
            (p.z / self.cell).floor() as i32,
        )
    }

    pub fn insert(&mut self, index: usize, pos: Vec3) {
        self.map.entry(self.key(pos)).or_default().push(index as u32);
    }

    /// pos 주변 반경 radius 안에 들어올 수 있는 후보 인덱스를 콜백으로 전달.
    /// (격자 단위로 보수적으로 추리므로, 콜백 안에서 실제 거리 검사를 해야 한다)
    pub fn for_each_near(&self, pos: Vec3, radius: f32, mut f: impl FnMut(usize)) {
        let r = (radius / self.cell).ceil() as i32;
        let k = self.key(pos);
        for dx in -r..=r {
            for dy in -r..=r {
                for dz in -r..=r {
                    if let Some(v) = self.map.get(&(k + IVec3::new(dx, dy, dz))) {
                        for &i in v {
                            f(i as usize);
                        }
                    }
                }
            }
        }
    }
}

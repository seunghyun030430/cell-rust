//! 선택한 셀의 실제 3D 미리보기. 전용 퍼스펙티브 카메라가 레이어 2의 리그(몸체 타원체 +
//! 부속기관)를 텍스처로 렌더하고, 우측 패널 슬롯(`CellPreviewSlot`)에 `ImageNode`로 띄운다.
//! 마우스 좌드래그(프리뷰 위)로 회전, 가만히 두면 천천히 자동 회전한다.

use bevy::camera::visibility::RenderLayers;
use bevy::camera::RenderTarget;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;

use crate::cell::{spawn_appendages, CellAssets};
use crate::dna::Dna;

use super::hit::{cursor_in_rect, ui_node_rect};
use super::panels::{CellDetailView, CellListState, CellPreviewSlot};
use super::Selection;

/// 월드(레이어 0)·HUD(레이어 1)와 분리된 프리뷰 전용 렌더 레이어.
const PREVIEW_LAYER: usize = 2;
/// 렌더 타깃 텍스처 크기 (슬롯 212×138 비율, 2× 선명도).
const PREVIEW_TEX_W: u32 = 424;
const PREVIEW_TEX_H: u32 = 276;

#[derive(Resource)]
pub(super) struct Preview {
    /// 몸 색을 매 재빌드마다 갱신해 재사용 (새로 만들지 않아 에셋 누수 방지).
    material: Handle<StandardMaterial>,
    camera: Entity,
    /// 현재 떠 있는 리그(몸체+부속기관)의 루트.
    root: Option<Entity>,
    /// 리그가 어느 셀을 보여주는지 — 바뀌면 재빌드.
    shown: Option<Entity>,
    yaw: f32,
    pitch: f32,
}

#[derive(Component)]
pub(super) struct PreviewRoot;

#[derive(Component)]
pub(super) struct PreviewCamera;

/// 렌더 타깃 텍스처·프리뷰 카메라·조명 생성 + 슬롯에 ImageNode 부착. (setup_ui 이후 실행)
pub(super) fn setup_preview(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    slot: Query<Entity, With<CellPreviewSlot>>,
) {
    let image = images.add(Image::new_target_texture(
        PREVIEW_TEX_W,
        PREVIEW_TEX_H,
        TextureFormat::Rgba8Unorm,
        Some(TextureFormat::Rgba8UnormSrgb),
    ));

    let material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.6,
        ..default()
    });

    let layer = RenderLayers::layer(PREVIEW_LAYER);

    // 프리뷰 전용 조명 (레이어 2만 비춤) — 입체 음영을 만든다.
    commands.spawn((
        DirectionalLight { illuminance: 6000.0, ..default() },
        Transform::from_xyz(4.0, 6.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
        layer.clone(),
    ));

    // 프리뷰 카메라 → 텍스처로 렌더 (레이어 2만, 월드와 완전 분리). order<0 으로 메인 패스 전에 그림.
    let camera = commands
        .spawn((
            PreviewCamera,
            Camera3d::default(),
            Camera {
                order: -1,
                clear_color: ClearColorConfig::Custom(Color::srgb(0.05, 0.07, 0.10)),
                ..default()
            },
            RenderTarget::Image(image.clone().into()),
            Transform::from_xyz(0.0, 0.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
            layer,
        ))
        .id();

    if let Ok(slot) = slot.single() {
        commands.entity(slot).insert(ImageNode::new(image));
    }

    commands.insert_resource(Preview {
        material,
        camera,
        root: None,
        shown: None,
        yaw: 0.6,
        pitch: -0.3,
    });
}

/// 선택 변경 시 리그 재생성 + 마우스/자동 회전 + 형태에 맞춘 카메라 거리.
#[allow(clippy::too_many_arguments)]
pub(super) fn update_preview(
    mut commands: Commands,
    time: Res<Time>,
    selection: Res<Selection>,
    state: Res<CellListState>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    window: Single<&Window>,
    assets: Res<CellAssets>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut preview: ResMut<Preview>,
    cells: Query<&Dna>,
    slot: Query<(&ComputedNode, &UiGlobalTransform), With<CellPreviewSlot>>,
    mut roots: Query<&mut Transform, With<PreviewRoot>>,
    mut cams: Query<&mut Transform, (With<PreviewCamera>, Without<PreviewRoot>)>,
) {
    // 상세 보기 + 살아있는 선택 개체일 때만. 아니면 리그를 내린다(빈 화면).
    let sel = selection.0.filter(|&e| cells.contains(e));
    let active = state.view == CellDetailView::Detail && sel.is_some();
    if !active {
        if let Some(root) = preview.root.take() {
            commands.entity(root).despawn();
        }
        preview.shown = None;
        return;
    }
    let sel = sel.unwrap();
    let Ok(dna) = cells.get(sel) else { return };
    let axes = dna.body_axes_unit();

    // 회전: 프리뷰 위에서 좌드래그면 수동, 아니면 천천히 자동.
    let over = window.cursor_position().is_some_and(|c| {
        slot.single().map(|(n, t)| cursor_in_rect(c, ui_node_rect(n, t))).unwrap_or(false)
    });
    if over && buttons.pressed(MouseButton::Left) {
        preview.yaw -= motion.delta.x * 0.01;
        preview.pitch = (preview.pitch - motion.delta.y * 0.01).clamp(-1.4, 1.4);
    } else {
        preview.yaw += time.delta_secs() * 0.4;
    }
    let rot = Quat::from_euler(EulerRot::YXZ, preview.yaw, preview.pitch, 0.0);

    // 선택이 바뀌면 리그(몸체 타원체 + 부속기관)를 재생성.
    if preview.shown != Some(sel) {
        if let Some(root) = preview.root.take() {
            commands.entity(root).despawn();
        }
        if let Some(mat) = materials.get_mut(&preview.material) {
            let c = dna.color();
            mat.base_color = c;
            mat.emissive = LinearRgba::from(c) * 0.25;
        }
        let cilia: Vec<(Vec3, Vec3, Vec3, f32)> =
            dna.cilia.iter().map(|c| (c.pos, c.fwd, c.trans, c.power)).collect();
        let (teeth, mouth_dir, mouth_size) = (dna.teeth, dna.mouth_dir(), dna.mouth.size);
        let material = preview.material.clone();
        let sphere = assets.sphere.clone();
        let layer = RenderLayers::layer(PREVIEW_LAYER);
        let root = commands
            .spawn((PreviewRoot, Transform::from_rotation(rot), Visibility::default(), layer.clone()))
            .with_children(|p| {
                // 몸체: 구체 메시를 체형 타원체로 (월드와 동일한 axes).
                p.spawn((
                    Mesh3d(sphere),
                    MeshMaterial3d(material),
                    Transform::from_scale(axes),
                    layer.clone(),
                ));
                spawn_appendages(p, &assets, axes, teeth, mouth_dir, mouth_size, &cilia, layer.clone());
            })
            .id();
        preview.root = Some(root);
        preview.shown = Some(sel);

        // 카메라 거리: 가장 긴 축 + 부속기관 여유가 화면에 들어오게.
        let dist = (axes.max_element() * 1.05 + 1.4) * 3.0;
        if let Ok(mut cam_t) = cams.get_mut(preview.camera) {
            *cam_t = Transform::from_xyz(0.0, 0.0, dist).looking_at(Vec3::ZERO, Vec3::Y);
        }
    }

    // 매 프레임 회전 적용 (재빌드 직후 프레임은 스폰 시 회전이 이미 반영됨).
    if let Some(root) = preview.root {
        if let Ok(mut t) = roots.get_mut(root) {
            t.rotation = rot;
        }
    }
}

//! 궤도 카메라: 우클릭 드래그 회전, 스크롤 줌, WASD 이동, R/F 상하.

use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::prelude::*;

use crate::cell::Cell;
use crate::config::*;

/// 메인 월드 카메라 표식. 프리뷰용 `Camera3d`(ui::preview)가 추가된 뒤로 `Single<.., With<Camera3d>>`
/// 가 "정확히 1개"를 잃어 조용히 멈췄다 — 이 마커로 메인 카메라만 콕 집는다.
#[derive(Component)]
pub struct MainCamera;

#[derive(Resource)]
pub struct OrbitCamera {
    pub focus: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    /// 포커스 버튼으로 고정한 셀. WASD/R/F 패닝 전까지 매 프레임 focus를 맞춘다.
    pub follow: Option<Entity>,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            focus: Vec3::new(0.0, -DEPTH * 0.4, 0.0),
            yaw: 0.6,
            pitch: -0.35,
            distance: 380.0,
            follow: None,
        }
    }
}

fn setup_camera(mut commands: Commands, orbit: Res<OrbitCamera>) {
    commands.spawn((
        Camera3d::default(),
        MainCamera,
        Transform::from_translation(orbit.camera_position()).looking_at(orbit.focus, Vec3::Y),
        DistanceFog {
            color: Color::srgb(0.02, 0.10, 0.18),
            falloff: FogFalloff::Linear { start: 140.0, end: 720.0 },
            ..default()
        },
        // UI(패널/막대)는 이 3D 카메라에 그린다. 신경망 HUD용 2D 카메라와 분리하기 위함.
        bevy::ui::IsDefaultUiCamera,
    ));
}

impl OrbitCamera {
    fn camera_position(&self) -> Vec3 {
        let rot = Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0);
        self.focus + rot * (Vec3::Z * self.distance)
    }
}

fn control_camera(
    real_time: Res<Time<Real>>,
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse_motion: Res<AccumulatedMouseMotion>,
    mouse_scroll: Res<AccumulatedMouseScroll>,
    over_ui: Res<crate::ui::CursorOverUi>,
    mut orbit: ResMut<OrbitCamera>,
    mut camera: Single<&mut Transform, With<MainCamera>>,
    cells: Query<&GlobalTransform, With<Cell>>,
) {
    let dt = real_time.delta_secs();

    let user_panning = keys.pressed(KeyCode::KeyW)
        || keys.pressed(KeyCode::KeyS)
        || keys.pressed(KeyCode::KeyD)
        || keys.pressed(KeyCode::KeyA)
        || keys.pressed(KeyCode::KeyR)
        || keys.pressed(KeyCode::KeyF);
    if user_panning {
        orbit.follow = None;
    } else if let Some(entity) = orbit.follow {
        match cells.get(entity) {
            Ok(t) => {
                orbit.focus = t.translation();
                orbit.focus.y = orbit.focus.y.clamp(-DEPTH, 20.0);
            }
            Err(_) => orbit.follow = None,
        }
    }

    // 좌클릭 드래그: 회전 (제자리 클릭은 ui::pick_cell 이 선택으로 처리).
    // 커서가 패널 위면 회전하지 않는다 — 프리뷰 드래그(ui::update_preview)가 가로채게.
    if buttons.pressed(MouseButton::Left) && !over_ui.0 {
        orbit.yaw -= mouse_motion.delta.x * 0.005;
        orbit.pitch =
            (orbit.pitch - mouse_motion.delta.y * 0.005).clamp(-1.5, 1.5);
    }

    // 스크롤: 줌 (한 번에 너무 확 당겨지지 않도록 천천히).
    // 커서가 패널 위면 줌 대신 패널 스크롤(ui::scroll_right_panel)이 처리한다.
    if !over_ui.0 {
        let zoom = (mouse_scroll.delta.y * 0.03).clamp(-0.2, 0.2);
        orbit.distance = (orbit.distance * (1.0 - zoom)).clamp(10.0, 1100.0);
    }

    // WASD: 수평 이동, R/F: 상하 이동
    let rot = Quat::from_euler(EulerRot::YXZ, orbit.yaw, 0.0, 0.0);
    let forward = rot * -Vec3::Z;
    let right = rot * Vec3::X;
    let pan_speed = orbit.distance * 0.5;
    let mut pan = Vec3::ZERO;
    if keys.pressed(KeyCode::KeyW) { pan += forward; }
    if keys.pressed(KeyCode::KeyS) { pan -= forward; }
    if keys.pressed(KeyCode::KeyD) { pan += right; }
    if keys.pressed(KeyCode::KeyA) { pan -= right; }
    if keys.pressed(KeyCode::KeyR) { pan += Vec3::Y; }
    if keys.pressed(KeyCode::KeyF) { pan -= Vec3::Y; }
    orbit.focus += pan * pan_speed * dt;
    orbit.focus.y = orbit.focus.y.clamp(-DEPTH, 20.0);

    camera.translation = orbit.camera_position();
    camera.look_at(orbit.focus, Vec3::Y);
}

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<OrbitCamera>()
            .add_systems(Startup, setup_camera)
            .add_systems(Update, control_camera);
    }
}

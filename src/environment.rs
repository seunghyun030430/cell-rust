//! 바다 환경: 태양광(수면에서 들어오는 햇빛), 주변광, 해저면, 경계 표시.

use bevy::prelude::*;

use crate::config::*;

fn setup_environment(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // 수면을 통과해 들어오는 태양광
    commands.spawn((
        DirectionalLight {
            illuminance: 9000.0,
            shadows_enabled: false,
            color: Color::srgb(0.8, 0.95, 1.0),
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -1.1, 0.4, 0.0)),
    ));

    // 해저면 (모래)
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(HALF_X * 2.4, HALF_Z * 2.4))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.32, 0.30, 0.22),
            perceptual_roughness: 1.0,
            ..default()
        })),
        Transform::from_xyz(0.0, -DEPTH, 0.0),
    ));
}

/// 바다 경계를 와이어프레임으로 표시
fn draw_bounds(mut gizmos: Gizmos) {
    gizmos.primitive_3d(
        &Cuboid::new(HALF_X * 2.0, DEPTH, HALF_Z * 2.0),
        Isometry3d::from_translation(Vec3::new(0.0, -DEPTH / 2.0, 0.0)),
        Color::srgba(0.4, 0.7, 1.0, 0.4),
    );
}

pub struct EnvironmentPlugin;

impl Plugin for EnvironmentPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_environment)
            .add_systems(Update, draw_bounds);
    }
}

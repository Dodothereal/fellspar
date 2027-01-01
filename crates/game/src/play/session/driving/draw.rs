use super::*;
use crate::models::vehicles;
use fellspar_core::vehicle::Transform;

fn place(stage: &mut Stage, w: &World, eye: DVec3, pose: Transform) {
    let c = (pose.pos + DVec3::Y * 1.15).floor().as_ivec3();
    stage.light = light(w.light_at(c.x, c.y, c.z));
    stage.at = Mat4::from_rotation_translation(pose.rotation().as_quat(), (pose.pos - eye).as_vec3());
    stage.flags = 0;
}

fn model(stage: &mut Stage, v: &Vehicle, occupied: bool) {
    let pose = vehicles::Pose {
        steer: v.steer as f32,
        roll: v.roll as f32,
        rotor: v.rotor as f32,
        power: v.power as f32,
        brake: v.brake,
        gear: v.gear as f32,
        firing: v.firing as f32,
        occupied,
    };
    vehicles::draw(stage, v.kind, &pose);
}

impl Session {
    pub(in crate::play::session) fn draw_vehicles(&self, stage: &mut Stage, scene: &Scene, aspect: f32, alpha: f64, shadows: bool) {
        let fleet = &self.sim.fleet;
        if fleet.is_empty() && fleet.shots().is_empty() {
            return;
        }
        let k = (self.move_left / MOVE_DT).clamp(0.0, 1.0);
        let hide = self.vehicle_camera(k).is_some_and(|view| view.hide_model);
        let frustum = scene.frustum(aspect);
        let mirror = scene.water_frustum(aspect);
        for (i, v) in fleet.vehicles().iter().enumerate() {
            let occupied = fleet.occupied(i);
            if occupied && hide {
                continue;
            }
            let pose = v.pose(if occupied { k } else { alpha });
            let delta = (pose.pos - scene.eye).as_vec3();
            let far = delta.length_squared();
            if far > 220.0 * 220.0
                || (far > 25.0 * 25.0 && !frustum.touches(delta, 7.0) && !mirror.can_reflect(delta, 7.0, scene.submerged == 1))
            {
                continue;
            }
            place(stage, &self.sim.world, scene.eye, pose);
            model(stage, v, occupied);
            if shadows && v.grounded && far < 60.0 * 60.0 {
                stage.vehicle_shade(v.kind, delta, pose.yaw as f32);
            }
        }

        let plain = skin_layer(Skin::Plain);
        stage.flags = 0;
        for shot in fleet.shots() {
            let p = shot.last.lerp(shot.pos, alpha);
            let dir = shot.velocity.normalize_or_zero().as_vec3();
            let rel = (p - scene.eye).as_vec3();
            if rel.length_squared() < 1.0 {
                continue;
            }
            stage.at = Mat4::from_rotation_translation(Quat::from_rotation_arc(Vec3::NEG_Z, dir), rel);
            if shot.rocket {
                stage.cube(Vec3::ZERO, vec3(0.185, 0.185, 1.15), plain, rgb(0xE2ECFC));
                stage.cube(vec3(0.0, 0.0, -0.62), vec3(0.13, 0.13, 0.20), plain, rgb(0x313B55));
                stage.lamp(vec3(0.0, 0.0, 0.85), vec3(0.14, 0.14, 0.61), plain, rgb(0xFFFBA5), 1.0);
                stage.lamp(vec3(0.0, 0.0, 1.44), vec3(0.09, 0.09, 0.76), plain, rgb(0xFF7634), 1.0);
            } else {
                stage.lamp(Vec3::ZERO, vec3(0.072, 0.072, 1.55), plain, rgb(0xFFF5B2), 1.0);
                stage.lamp(vec3(0.0, 0.0, 1.26), vec3(0.046, 0.046, 0.97), plain, rgb(0xFF8F40), 1.0);
            }
        }
        stage.at = Mat4::IDENTITY;
    }

    pub(in crate::play::session) fn draw_placement(&self, stage: &mut Stage, eye: DVec3) {
        let Some(plan) = self.ride.plan else { return };
        let preview = self.sim.preview_vehicle(plan);
        let v = preview.vehicle;
        if v.at.pos.distance(eye) < 1.8 {
            return;
        }
        place(stage, &self.sim.world, eye, v.at);
        let ok = preview.issue.is_none();
        let color = rgb(if ok { 0x72FFE6 } else { 0xFF5341 });
        if !ok {
            stage.flags |= 0x00FF_0000;
        }
        model(stage, &v, false);
        stage.flags = UNLIT;
        // Corner brackets and a chevron show both footprint and heading.
        let extent = v.kind.size().as_vec3() * 0.5 + 0.12;
        let plain = skin_layer(Skin::Plain);
        for side in [-1.0, 1.0] {
            for end in [-1.0, 1.0] {
                let p = vec3(side * extent.x, 0.065, end * extent.z);
                stage.cube(p - Vec3::X * (side * 0.275), vec3(0.62, 0.075, 0.075), plain, color);
                stage.cube(p - Vec3::Z * (end * 0.275), vec3(0.075, 0.075, 0.62), plain, color);
                stage.cube(p + Vec3::Y * 0.18, vec3(0.075, 0.42, 0.075), plain, color);
            }
            stage.joint(vec3(side * 0.23, extent.y * 2.0 + 0.12, -0.45), Quat::from_rotation_y(side * 0.77), |s| {
                s.cube(Vec3::ZERO, vec3(0.1, 0.09, 0.77), plain, color);
            });
        }
        stage.at = Mat4::IDENTITY;
        stage.flags = 0;
    }
}

use super::*;

impl Particles {
    /// Add visible specks to the stage. The actor pass uses an alpha cutout,
    /// so fade with scale and keep the luminous parts smaller than a chip.
    pub fn draw(&self, stage: &mut Stage, w: &World, eye: DVec3, face: Quat) {
        let forward = face * Vec3::NEG_Z;
        let old_light = stage.light;
        let plain = skin_layer(Skin::Plain);
        for s in &self.list {
            let mut rel = (s.pos - eye).as_vec3();
            match s.form {
                Form::Ember => rel.x += (s.spin + s.age * 3.2).sin() * 0.095,
                Form::Mote => rel.y += (s.spin + s.age * 1.8).sin() * 0.14,
                _ => {}
            }
            let depth = rel.dot(forward);
            let range = if matches!(s.form, Form::Fire | Form::Plume) { 210.0 } else { 64.0 };
            if depth <= 0.15 || rel.length_squared() > range * range {
                continue;
            }

            // Cap angular size BEFORE shrinking. Even a shard passing right
            // across the lens should still look like a few coloured pixels.
            let (limit, fade_in, fade_out) = match s.form {
                Form::Chip { .. } => (0.068, 0.0, 0.65),
                Form::Leaf { .. } | Form::Dust => (0.085, 0.15, 0.45),
                Form::Plume => (0.105, 0.10, 0.58),
                Form::Fire => (0.15, 0.06, 0.77),
                Form::Shard => (0.023, 0.10, 0.50),
                Form::Ember | Form::Mote => (0.011, 0.27, 0.36),
                Form::Spark | Form::Drop => (0.024, 0.0, 0.4),
            };
            let t = s.age / s.life;
            let envelope = ((1.0 - t) / fade_out).min(1.0);
            let envelope = if fade_in > 0.0 { envelope.min(t / fade_in) } else { envelope };
            let size = s.size.min((depth - 0.15) * limit) * envelope;
            if size < 0.001 * depth {
                continue;
            }
            let c = s.pos.floor().as_ivec3();
            stage.light = light(w.light_at(c.x, c.y, c.z));
            match s.form {
                Form::Chip { layer, u, v } => {
                    let turn = Quat::from_rotation_y(s.spin) * Quat::from_rotation_z(s.spin * 0.7);
                    stage.at = Mat4::from_rotation_translation(turn, rel);
                    stage.push(Vec3::ZERO, vec3(1.0, 0.64, 0.8) * size, all_faces(layer), s.tint, Vec4::new(u, v, 0.9, 0.9), 0);
                }
                Form::Leaf { layer, u, v } => {
                    stage.at = Mat4::from_rotation_translation(face * Quat::from_rotation_z(s.spin), rel);
                    stage.push(Vec3::ZERO, vec3(size, size, 0.001), all_faces(layer), s.tint, Vec4::new(u, v, 0.16, 0.16), CARD | WHOLE);
                }
                Form::Plume | Form::Dust => {
                    stage.at = Mat4::from_rotation_translation(face * Quat::from_rotation_z(s.spin + t * 0.5), rel);
                    stage.card(Vec3::ZERO, glam::vec2(size, size * 0.82), skin_layer(Skin::Puff), s.tint);
                }
                Form::Fire => {
                    let turn = Quat::from_rotation_y(s.spin) * Quat::from_rotation_x(s.spin * 0.36 + t * 1.6);
                    stage.at = Mat4::from_rotation_translation(turn, rel);
                    let hot = if t < 0.16 { rgb(0xFFFBD1) } else if t < 0.5 { s.tint } else { rgb(0xFE4F12) };
                    stage.lamp(Vec3::ZERO, vec3(1.0, 0.94, 1.03) * size, plain, hot, 0.88 - 0.5 * t);
                }
                Form::Shard => {
                    // A darker shaft with a bright chipped end. The stone's
                    // cyan travels with you, interleaved with local minerals.
                    let (base, tip) = match w.generator.dimension {
                        Dimension::Cinder if s.spin < 3.6 => (rgb(0xFF6326), rgb(0xFFCA5C)),
                        Dimension::Aether if s.spin < 3.6 => (rgb(0x9E60ED), rgb(0xFFC1E5)),
                        _ => (rgb(0x1DAFC4), s.tint),
                    };
                    let turn = Quat::from_rotation_y(s.spin + t * 3.0) * Quat::from_rotation_z(s.spin + t * 4.0);
                    stage.at = Mat4::from_rotation_translation(turn, rel);
                    stage.lamp(Vec3::ZERO, vec3(0.54, 1.0, 0.44) * size, plain, base, 0.42);
                    stage.lamp(vec3(0.08, 0.66, 0.0) * size, vec3(0.38, 0.34, 0.36) * size, plain, tip, 0.78);
                }
                Form::Spark | Form::Ember => {
                    let pulse = (s.spin + s.age * 5.0).sin();
                    stage.at = Mat4::from_rotation_translation(Quat::from_rotation_z(pulse * 0.48), rel);
                    stage.lamp(Vec3::ZERO, vec3(0.7, 1.0, 0.7) * size, plain, s.tint, 0.58 + pulse * 0.18);
                }
                Form::Mote => {
                    let turn = Quat::from_rotation_z((s.spin + s.age * 1.8).cos() * 0.4);
                    stage.at = Mat4::from_rotation_translation(turn, rel);
                    stage.lamp(Vec3::ZERO, vec3(1.15, 0.75, 0.86) * size, plain, s.tint, 0.4);
                    if s.spin < 2.0 {
                        stage.lamp(Vec3::NEG_X * size * 1.42, Vec3::splat(size * 0.48), plain, s.tint, 0.26);
                    }
                }
                Form::Drop => {
                    // Stretch while rising or falling, bead up at the apex.
                    let stretch = 1.0 + s.vel.y.abs().min(5.0) * 0.17;
                    stage.at = Mat4::from_translation(rel);
                    stage.lamp(Vec3::ZERO, vec3(0.72, stretch, 0.72) * size, plain, s.tint, 0.06);
                }
            }
        }
        stage.at = Mat4::IDENTITY;
        stage.light = old_light;
    }
}

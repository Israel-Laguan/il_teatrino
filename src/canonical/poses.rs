//! Editor poses shared with the standalone fixture checks.

pub fn canonical_pose_spec(preset: &str) -> Option<&'static str> {
    match preset {
        "t_pose" => Some(""),
        "stand_idle" => Some("upper_arm.L=0,-5,-72;forearm.L=0,-10,0;upper_arm.R=0,5,72;forearm.R=0,10,0"),
        "stand_talk" => Some("spine=3,0,0;upper_arm.L=15,-25,-55;forearm.L=0,-65,0;upper_arm.R=0,5,72;forearm.R=0,10,0"),
        "seated" => Some(
            "spine=4,0,0;chest=-4,0,0;upper_arm.L=0,-15,-65;forearm.L=0,-65,0;upper_arm.R=0,15,65;forearm.R=0,65,0;thigh.L=-85,0,0;shin.L=85,0,0;thigh.R=-85,0,0;shin.R=85,0,0",
        ),
        "aim_pistol" => Some(
            "spine=2,12,0;chest=0,8,0;neck=0,-10,0;head=0,-10,0;upper_arm.L=0,-10,-72;forearm.L=0,-20,0;upper_arm.R=0,85,5;forearm.R=0,5,0;thigh.L=-8,0,0;shin.L=8,0,0;thigh.R=10,0,0;shin.R=10,0,0",
        ),
        "write_pad_knee" => Some(
            "spine=10,0,0;head=18,0,0;upper_arm.L=25,-15,-45;forearm.L=0,-75,0;upper_arm.R=20,25,45;forearm.R=0,80,0;thigh.L=-75,0,0;shin.L=75,0,0;thigh.R=-75,0,0;shin.R=75,0,0",
        ),
        _ => None,
    }
}

pub(crate) fn parse_bone_overrides(spec: &str) -> Vec<(&str, [f32; 3])> {
    let mut out = Vec::new();
    for entry in spec.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let Some((bone, vals)) = entry.split_once('=') else {
            continue;
        };
        let parts: Vec<f32> = vals.split(',').filter_map(|s| s.trim().parse::<f32>().ok()).collect();
        if parts.len() == 3 {
            out.push((bone.trim(), [parts[0], parts[1], parts[2]]));
        }
    }
    out
}

//! Starter ForgeScript (`.rf`) code templates for the Script Editor & Project Templates.

/// Built-in starter script presets offered when creating a new script in the editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptPreset {
    /// Minimal `on_start` / `on_update` skeleton.
    Empty,
    /// 4-directional WASD / Arrow 2D top-down character controller.
    TopDown2D,
    /// 2D platformer controller with horizontal movement and Space jump.
    Platformer2D,
    /// 3D WASD ground mover + smooth Y-axis rotation.
    Mover3D,
    /// Smooth sine-wave floating & spinning showcase behavior.
    Oscillator,
    /// Endless 2D Flappy Bird gravity, flap impulse, tilt, and floor/ceiling bounds.
    FlappyBird2D,
    /// Endless scrolling 2D obstacle pipe / coin that wraps infinitely across the screen.
    FlappyPipe2D,
    /// Simple 3D First-Person Shooter controller (WASD move, Q/E or Arrows turn, Space jump, F fire).
    FpsController3D,
    /// Patrolling 3D shooting target drone for the 3D FPS Arena template.
    FpsTarget3D,
    /// Forward-firing 3D plasma bolt triggered by `F` or `Enter`.
    FpsBolt3D,
}

impl ScriptPreset {
    /// All available presets in UI order.
    pub const ALL: [Self; 10] = [
        Self::Empty,
        Self::TopDown2D,
        Self::Platformer2D,
        Self::Mover3D,
        Self::Oscillator,
        Self::FlappyBird2D,
        Self::FlappyPipe2D,
        Self::FpsController3D,
        Self::FpsTarget3D,
        Self::FpsBolt3D,
    ];

    /// Display label in the New Script dialog.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Empty => "Empty Behavior",
            Self::TopDown2D => "2D Top-Down Player",
            Self::Platformer2D => "2D Platformer Controller",
            Self::Mover3D => "3D WASD Character / Mover",
            Self::Oscillator => "Float & Spin Oscillator",
            Self::FlappyBird2D => "Flappy Bird Controller (2D)",
            Self::FlappyPipe2D => "Endless Scrolling Pipe (2D)",
            Self::FpsController3D => "3D FPS Player Controller",
            Self::FpsTarget3D => "3D FPS Target Drone",
            Self::FpsBolt3D => "3D FPS Laser Bolt",
        }
    }
}

/// Returns clean, ready-to-run ForgeScript source code for the requested [`ScriptPreset`].
#[must_use]
pub const fn script_preset_source(preset: ScriptPreset) -> &'static str {
    match preset {
        ScriptPreset::Empty => {
            r#"// ForgeScript (.rf) — RustForge Engine Behavior
export var speed = 1.0

fn on_start() {
    log("Script ready on " + self.name)
}

fn on_update(dt) {
    // Runs every frame during Play Mode (Ctrl+P)
}
"#
        }
        ScriptPreset::TopDown2D => {
            r#"// 2D Top-Down Player Controller (WASD / Arrow Keys)
export var move_speed = 240.0

fn on_start() {
    log("Top-Down Hero spawned: " + self.name)
}

fn on_update(dt) {
    let ix = input_axis("A", "D") + input_axis("ArrowLeft", "ArrowRight")
    let iy = input_axis("S", "W") + input_axis("ArrowDown", "ArrowUp")

    let dx = clamp(ix, -1.0, 1.0) * move_speed * dt
    let dy = clamp(iy, -1.0, 1.0) * move_speed * dt
    move_by(dx, dy, 0.0)

    if is_key_just_pressed("Space") {
        play_sound("assets/audio/chime.wav", 0.7)
        log("Action triggered at X=" + self.x + ", Y=" + self.y)
    }
}
"#
        }
        ScriptPreset::Platformer2D => {
            r#"// 2D Platformer Controller (A/D Move, Space Jump)
export var run_speed = 220.0
export var jump_power = 1.0

fn on_start() {
    log("2D Platformer Player ready: " + self.name)
}

fn on_update(dt) {
    let horiz = input_axis("A", "D") + input_axis("ArrowLeft", "ArrowRight")
    let dir = clamp(horiz, -1.0, 1.0)
    move_by(dir * run_speed * dt, 0.0, 0.0)

    if is_key_just_pressed("Space") {
        jump_2d(dir * jump_power)
        play_sound("assets/audio/jump.wav", 0.75)
    }
}
"#
        }
        ScriptPreset::Mover3D => {
            r#"// 3D Character / Object Controller (WASD Move, Q/E Rotate, Space Bounce)
export var move_speed = 4.5
export var turn_speed = 2.0

fn on_start() {
    log("3D Controller active on " + self.name)
}

fn on_update(dt) {
    let mx = input_axis("A", "D")
    let mz = input_axis("W", "S")
    let turn = input_axis("E", "Q")

    move_by(mx * move_speed * dt, 0.0, mz * move_speed * dt)
    rotate_y(turn * turn_speed * dt)

    if is_key_just_pressed("Space") {
        bounce_3d()
        play_sound("assets/audio/bounce.wav", 0.75)
    }
}
"#
        }
        ScriptPreset::Oscillator => {
            r#"// Smooth Floating & Spinning Oscillator (Works in 2D and 3D)
export var amplitude = 0.35
export var frequency = 2.5
export var spin_speed = 1.4

fn on_start() {
    log("Oscillator started on " + self.name)
}

fn on_update(dt) {
    let bob = sin(time() * frequency) * amplitude * dt
    move_by(0.0, bob, 0.0)
    rotate_y(spin_speed * dt)
}
"#
        }
        ScriptPreset::FlappyBird2D => {
            r#"// Flappy Bird Endless — Player Bird Controller (Space / W / ArrowUp to Flap!)
export var gravity = 880.0
export var flap_impulse = 320.0
export var max_fall_speed = 480.0
export var floor_y = -195.0
export var ceiling_y = 210.0
export var vel_y = 0.0
export var score_timer = 0.0
export var score = 0.0

fn on_start() {
    vel_y = 140.0
    score_timer = 0.0
    score = 0.0
    log("Flappy Bird Endless started! Press Space / W / Up to flap.")
}

fn on_update(dt) {
    // Flap upward on Space, W, or ArrowUp
    if is_key_just_pressed("Space") || is_key_just_pressed("W") || is_key_just_pressed("ArrowUp") {
        vel_y = flap_impulse
        play_sound("assets/audio/jump.wav", 0.75)
    }

    // Integrate gravity and vertical velocity
    vel_y = clamp(vel_y - gravity * dt, -max_fall_speed, flap_impulse)
    self.y = self.y + vel_y * dt

    // Smooth nose pitch tilt matching climb vs dive
    self.rot_z = clamp(vel_y * 0.0018, -0.75, 0.55)

    // Keep bird inside sky ceiling and recover cleanly on ground touch (endless mode)
    if self.y > ceiling_y {
        self.y = ceiling_y
        vel_y = 0.0
    }
    if self.y < floor_y {
        self.y = 40.0
        vel_y = flap_impulse * 0.85
        score = 0.0
        play_sound("assets/audio/bounce.wav", 0.7)
        warn("Touched ground — respawned cleanly! Score reset to 0.")
    }

    // Endless survival score ticker (1 point every ~1.25s survived)
    score_timer = score_timer + dt
    if score_timer >= 1.25 {
        score_timer = score_timer - 1.25
        score = score + 1.0
        play_sound("assets/audio/chime.wav", 0.35)
        log("Flappy Endless Score: " + score)
    }
}
"#
        }
        ScriptPreset::FlappyPipe2D => {
            r#"// Flappy Bird Endless — Infinite Wrapping Pipe & Gap Generator ("Tanpa Ujung")
export var scroll_speed = 185.0
export var wrap_left_x = -460.0
export var wrap_right_x = 460.0
export var base_y = 195.0
export var gap_variation = 88.0
export var phase = 0.0
export var wave_index = 0.0

fn on_start() {
    let shift = sin(phase) * gap_variation
    self.y = base_y + shift
}

fn on_update(dt) {
    // Gradually accelerate slightly as time progresses while staying fair
    let speed = scroll_speed + clamp(time() * 2.5, 0.0, 140.0)
    self.x = self.x - speed * dt

    // Wrap endlessly from left edge back to right edge with deterministic new gap height
    if self.x < wrap_left_x {
        self.x = self.x + (wrap_right_x - wrap_left_x)
        wave_index = wave_index + 1.0
        let shift = sin(phase + wave_index * 1.65) * gap_variation
        self.y = base_y + shift
    }
}
"#
        }
        ScriptPreset::FpsController3D => {
            r#"// Simple 3D FPS Controller (WASD Move, Q/E or Left/Right Aim, Space Jump, F/Enter Fire)
export var move_speed = 5.2
export var turn_speed = 2.1
export var jump_speed = 5.6
export var gravity = 15.0
export var eye_height = 1.15
export var arena_limit = 5.2
export var vel_y = 0.0
export var shots_fired = 0.0

fn on_start() {
    vel_y = 0.0
    shots_fired = 0.0
    log("3D FPS Arena ready! WASD: Move | Q/E or Arrows: Turn | Space: Jump | F/Enter: Fire")
}

fn on_update(dt) {
    // Turn left / right with Q/E or ArrowLeft/ArrowRight
    let turn = input_axis("E", "Q") + input_axis("ArrowRight", "ArrowLeft")
    self.rot_y = self.rot_y + clamp(turn, -1.0, 1.0) * turn_speed * dt

    // Compute camera-facing forward & right vectors in XZ plane
    let fwd_x = -sin(self.rot_y)
    let fwd_z = -cos(self.rot_y)
    let right_x = cos(self.rot_y)
    let right_z = -sin(self.rot_y)

    let move_fwd = input_axis("S", "W") + input_axis("ArrowDown", "ArrowUp")
    let move_strafe = input_axis("A", "D")

    let dx = (fwd_x * move_fwd + right_x * move_strafe) * move_speed * dt
    let dz = (fwd_z * move_fwd + right_z * move_strafe) * move_speed * dt
    self.x = clamp(self.x + dx, -arena_limit, arena_limit)
    self.z = clamp(self.z + dz, -arena_limit, arena_limit)

    // Jump & gravity
    if is_key_just_pressed("Space") && self.y <= eye_height + 0.02 {
        vel_y = jump_speed
        play_sound("assets/audio/jump.wav", 0.65)
    }
    vel_y = vel_y - gravity * dt
    self.y = self.y + vel_y * dt
    if self.y < eye_height {
        self.y = eye_height
        vel_y = 0.0
    }

    // Fire blaster with F or Enter
    if is_key_just_pressed("F") || is_key_just_pressed("Enter") {
        shots_fired = shots_fired + 1.0
        play_sound("assets/audio/bounce.wav", 0.8)
        log("Blaster fired! Shot #" + shots_fired)
    }
}
"#
        }
        ScriptPreset::FpsTarget3D => {
            r#"// 3D FPS Arena — Moving & Bobbing Target Drone
export var center_x = 0.0
export var base_y = 1.6
export var patrol_range = 2.6
export var patrol_speed = 1.4
export var phase = 0.0

fn on_start() {
    log("Target Drone online: " + self.name)
}

fn on_update(dt) {
    let t = time() * patrol_speed + phase
    self.x = center_x + sin(t) * patrol_range
    self.y = base_y + cos(t * 2.0) * 0.25
    rotate_y(1.8 * dt)
}
"#
        }
        ScriptPreset::FpsBolt3D => {
            r#"// 3D FPS Arena — Firing Plasma Bolt (Press F or Enter to Shoot!)
export var bolt_speed = 24.0
export var max_range = 14.0
export var active = 0.0
export var travel = 0.0
export var dir_x = 0.0
export var dir_z = -1.0
export var yaw_track = 0.0
export var player_x = 0.0
export var player_z = 4.5

fn on_start() {
    active = 0.0
    travel = 0.0
    self.y = -10.0
}

fn on_update(dt) {
    // Mirror FPS player motion so bolts launch from your muzzle position & heading
    let turn = input_axis("E", "Q") + input_axis("ArrowRight", "ArrowLeft")
    yaw_track = yaw_track + clamp(turn, -1.0, 1.0) * 2.1 * dt

    let fwd_x = -sin(yaw_track)
    let fwd_z = -cos(yaw_track)
    let right_x = cos(yaw_track)
    let right_z = -sin(yaw_track)
    let move_fwd = input_axis("S", "W") + input_axis("ArrowDown", "ArrowUp")
    let move_strafe = input_axis("A", "D")
    player_x = clamp(player_x + (fwd_x * move_fwd + right_x * move_strafe) * 5.2 * dt, -5.2, 5.2)
    player_z = clamp(player_z + (fwd_z * move_fwd + right_z * move_strafe) * 5.2 * dt, -5.2, 5.2)

    if is_key_just_pressed("F") || is_key_just_pressed("Enter") {
        active = 1.0
        travel = 0.0
        dir_x = fwd_x
        dir_z = fwd_z
        self.x = player_x + fwd_x * 0.9
        self.y = 1.05
        self.z = player_z + fwd_z * 0.9
        self.rot_y = yaw_track
    }

    if active > 0.5 {
        let step = bolt_speed * dt
        self.x = self.x + dir_x * step
        self.z = self.z + dir_z * step
        travel = travel + step
        if travel >= max_range {
            active = 0.0
            self.y = -10.0
            play_sound("assets/audio/chime.wav", 0.35)
        }
    }
}
"#
        }
    }
}

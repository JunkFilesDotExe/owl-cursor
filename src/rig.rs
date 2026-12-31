//! Every movable thing about the owl is one number (a channel) that chases a target on a damped
//! spring. A move only ever sets targets. The springs supply the easing, overshoot and follow-through,
//! which is why any move can interrupt any other without a jump.

macro_rules! channels {
    ($($name:ident = $w:expr, $z:expr, $rest:expr, $sway:expr;)*) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        #[derive(Clone, Copy)] #[repr(usize)]
        enum Ix { $($name),*, COUNT }
        $(pub const $name: usize = Ix::$name as usize;)*
        pub const N: usize = Ix::COUNT as usize;
        /// Spring stiffness (rad/s) and damping ratio. Low damping makes a loose, swingy part.
        const SPRING: [(f32, f32); N] = [$(($w, $z)),*];
        /// The relaxed standing pose.
        pub const REST: [f32; N] = [$($rest),*];
        /// How far one unit of a channel can move anything in the picture, in owl units. Rather too much than too little.
        pub const SWAY: [f32; N] = [$($sway),*];
    };
}
channels! {
    // name  stiffness damping rest sway
    YAW    = 11.0, 0.80,  0.0, 60.0;   // which way the body faces: 0 = viewer, + = screen right
    PITCH  = 14.0, 0.65,  0.06, 75.0;  // lean forward
    ROLL   = 16.0, 0.55,  0.0, 75.0;   // lean sideways
    TUMBLE = 10.5, 0.85,  0.0, 80.0;   // somersault
    LIFT   = 34.0, 0.65,  0.0, 1.0;   // body height above standing
    SQUASH = 24.0, 0.38,  0.0, 45.0;
    FLUFF  = 6.0,  0.90,  0.0, 6.0;
    HYAW   = 17.0, 0.72,  0.0, 45.0;   // the head is steered on its own, like a real owl's
    HPITCH = 18.0, 0.60,  0.0, 45.0;
    HROLL  = 13.0, 0.55,  0.0, 45.0;
    HDROP  = 18.0, 0.60,  0.0, 1.0;
    LOPEN  = 28.0, 0.70,  0.0, 60.0;   // wings: 0 folded, 1 spread
    ROPEN  = 28.0, 0.70,  0.0, 60.0;
    LFLAP  = 80.0, 0.80,  0.0, 60.0;   // wing angle, + = up
    RFLAP  = 80.0, 0.80,  0.0, 60.0;
    LFX    = 40.0, 0.80, -9.0, 1.5;   LFY = 46.0, 0.80, 0.0, 1.5;  LFZ = 40.0, 0.80, 5.0, 1.5;
    RFX    = 40.0, 0.80,  9.0, 1.5;   RFY = 46.0, 0.80, 0.0, 1.5;  RFZ = 40.0, 0.80, 5.0, 1.5;
    GRIP   = 30.0, 0.80,  0.0, 8.0;   // toes: 0 flat, 1 curled
    TAIL   = 13.0, 0.28,  0.0, 30.0;   // loose
    TFAN   = 14.0, 0.60,  0.0, 18.0;
    TUFT   = 15.0, 0.25,  0.0, 18.0;   // loose: ear tufts, + = up/perky
    LID    = 34.0, 0.95,  0.07, 18.0;  // 0 wide open, 1 shut
    WINK   = 40.0, 0.95,  0.0, 18.0;   // extra lid on one eye
    PUPIL  = 14.0, 0.60,  0.0, 6.0;   // -1 small, +1 huge
    GX     = 26.0, 0.90,  0.0, 9.0;
    GY     = 26.0, 0.90,  0.0, 9.0;
    BEAK   = 26.0, 0.80,  0.0, 10.0;   // 0 closed, 1 wide open
    DIZZY  = 9.0,  0.90,  0.0, 12.0;   // spirals in place of pupils
    SPIN   = 30.0, 1.00,  0.0, 10.0;   // which way the spirals point
    HAT    = 30.0, 1.00,  0.0, 4000.0; // which one: 0 none, 1 for winter, 2 for a party
    SLIP   = 9.0,  0.45,  0.0, 40.0;   // the hat: 0 straight, 1 over one eye
    FLOP   = 10.0, 0.22,  0.0, 25.0;   // loose: the end of the winter hat, + = away from its side
    BOARD  = 12.0, 0.55,  0.0, 150.0;  // a sign held up: 0 put away, 1 in the right wing, -1 in the left
    SAYS   = 30.0, 1.00,  0.0, 4000.0; // the number on it
    HORN   = 16.0, 0.60,  0.0, 60.0;   // a party horn: 0 none, 1 in the beak, 2 blown
    SNOW   = 30.0, 1.00,  0.0, 30.0;   // how much of it lies on the owl: 0 none, 1 as much as will stay
    TANGLE = 5.0,  0.90,  0.0, 150.0;  // how much of a string of lights is wound round the owl
    GLOW   = 30.0, 1.00,  0.0, 4000.0; // which of its bulbs are lit: they take turns
    SIZE   = 13.0, 0.75,  1.0, 130.0;
    MAIL   = 14.0, 0.60,  0.0, 40.0;   // the envelope in its beak: 0 none, 1 full size
}

pub struct Rig { pub x: [f32; N], pub v: [f32; N] }
impl Default for Rig { fn default() -> Self { Rig { x: REST, v: [0.0; N] } } }
impl Rig {
    pub fn step(&mut self, target: &[f32; N], dt: f32) {
        let n = (dt * 300.0).ceil().max(1.0);
        let h = dt / n;
        for _ in 0..n as usize {
            for i in 0..N {
                let (w, z) = SPRING[i];
                let a = w * w * (target[i] - self.x[i]) - 2.0 * z * w * self.v[i];
                self.v[i] += a * h;
                self.x[i] += self.v[i] * h;
            }
        }
    }
}

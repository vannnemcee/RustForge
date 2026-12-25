//! Engine-native keyboard and mouse button identifiers (decoupled from windowing backends).

/// Physical keyboard key codes supported by RustForge Engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyCode {
    /// Letter `A`.
    A,
    /// Letter `B`.
    B,
    /// Letter `C`.
    C,
    /// Letter `D`.
    D,
    /// Letter `E`.
    E,
    /// Letter `F`.
    F,
    /// Letter `G`.
    G,
    /// Letter `H`.
    H,
    /// Letter `I`.
    I,
    /// Letter `J`.
    J,
    /// Letter `K`.
    K,
    /// Letter `L`.
    L,
    /// Letter `M`.
    M,
    /// Letter `N`.
    N,
    /// Letter `O`.
    O,
    /// Letter `P`.
    P,
    /// Letter `Q`.
    Q,
    /// Letter `R`.
    R,
    /// Letter `S`.
    S,
    /// Letter `T`.
    T,
    /// Letter `U`.
    U,
    /// Letter `V`.
    V,
    /// Letter `W`.
    W,
    /// Letter `X`.
    X,
    /// Letter `Y`.
    Y,
    /// Letter `Z`.
    Z,
    /// Top-row digit `0`.
    Digit0,
    /// Top-row digit `1`.
    Digit1,
    /// Top-row digit `2`.
    Digit2,
    /// Top-row digit `3`.
    Digit3,
    /// Top-row digit `4`.
    Digit4,
    /// Top-row digit `5`.
    Digit5,
    /// Top-row digit `6`.
    Digit6,
    /// Top-row digit `7`.
    Digit7,
    /// Top-row digit `8`.
    Digit8,
    /// Top-row digit `9`.
    Digit9,
    /// Function key `F1`.
    F1,
    /// Function key `F2`.
    F2,
    /// Function key `F3`.
    F3,
    /// Function key `F4`.
    F4,
    /// Function key `F5`.
    F5,
    /// Function key `F6`.
    F6,
    /// Function key `F7`.
    F7,
    /// Function key `F8`.
    F8,
    /// Function key `F9`.
    F9,
    /// Function key `F10`.
    F10,
    /// Function key `F11`.
    F11,
    /// Function key `F12`.
    F12,
    /// Space bar.
    Space,
    /// Enter / Return key.
    Enter,
    /// Escape key.
    Escape,
    /// Tab key.
    Tab,
    /// Backspace key.
    Backspace,
    /// Delete key.
    Delete,
    /// Left arrow key.
    ArrowLeft,
    /// Right arrow key.
    ArrowRight,
    /// Up arrow key.
    ArrowUp,
    /// Down arrow key.
    ArrowDown,
    /// Left Shift modifier.
    ShiftLeft,
    /// Right Shift modifier.
    ShiftRight,
    /// Left Control modifier.
    ControlLeft,
    /// Right Control modifier.
    ControlRight,
    /// Left Alt modifier.
    AltLeft,
    /// Right Alt modifier.
    AltRight,
    /// Minus / hyphen key.
    Minus,
    /// Equal / plus key.
    Equal,
    /// Left bracket `[` key.
    BracketLeft,
    /// Right bracket `]` key.
    BracketRight,
}

/// Mouse buttons supported by RustForge Engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseButton {
    /// Primary (left) mouse button.
    Left,
    /// Secondary (right) mouse button.
    Right,
    /// Middle (scroll wheel click) mouse button.
    Middle,
    /// Mouse back navigation button.
    Back,
    /// Mouse forward navigation button.
    Forward,
    /// Additional platform-specific button index.
    Other(u16),
}

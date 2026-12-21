#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FireBinaryBuildOptions {
    pub strip_positions: bool,
    pub keep_debug_names: bool,
}

impl FireBinaryBuildOptions {
    pub fn default() -> Self {
        Self {
            strip_positions: false,
            keep_debug_names: false,
        }
    }
}

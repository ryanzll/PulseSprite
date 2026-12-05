use super::*;
use std::sync::mpsc;

// Platform adapter stub for platforms without a native floating-sprite window yet.
pub struct PetWindowHandle;

impl PetWindowHandle {
    pub fn spawn(_init: PetWindowInit) -> Result<(Self, Receiver<PetWindowEvent>), String> {
        let (_tx, rx) = mpsc::channel();
        Ok((Self, rx))
    }

    pub fn send(&self, _cmd: PetWindowCommand) {}
}

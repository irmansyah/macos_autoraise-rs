// src/wm/mod.rs — window manager abstraction

mod aerospace;
mod command;

use crate::config::Config;
use log::warn;

pub trait WindowManager {
    /// Refresh cached state if it is stale (cheap to call often).
    fn refresh_if_due(&mut self);
    /// Drop caches after a workspace or display change.
    fn invalidate(&mut self);
    /// May be cached. Used on hover.
    fn is_visible(&mut self, window_id: u32) -> bool;
    /// Never cached. Used right before a raise.
    fn is_visible_fresh(&mut self, window_id: u32) -> bool;
    fn is_floating(&self, window_id: u32) -> bool;
}

impl WindowManager for aerospace::AeroSpaceState {
    fn refresh_if_due(&mut self) { aerospace::AeroSpaceState::refresh_if_due(self) }
    fn invalidate(&mut self) { aerospace::AeroSpaceState::invalidate(self) }
    fn is_visible(&mut self, id: u32) -> bool { self.is_in_focused_workspace(id) }
    fn is_visible_fresh(&mut self, id: u32) -> bool { self.is_in_focused_workspace_fresh(id) }
    fn is_floating(&self, id: u32) -> bool { self.floating_window_ids.contains(&id) }
}

/// None means no window manager integration: every window can be raised.
pub fn build(cfg: &Config) -> Option<Box<dyn WindowManager>> {
    match cfg.backend().as_str() {
        "none" => None,
        "aerospace" => {
            let state = aerospace::AeroSpaceState::new(cfg.aerospace_refresh_cycles, cfg.poll_millis);
            if state.available { Some(Box::new(state)) } else { None }
        }
        "command" => match command::CommandWm::new(cfg) {
            Some(wm) => Some(Box::new(wm)),
            None => {
                warn!("window_manager = \"command\" needs [wm_command] list_visible");
                std::process::exit(1);
            }
        },
        other => {
            warn!("unknown window_manager '{other}' (use aerospace, command or none)");
            std::process::exit(1);
        }
    }
}

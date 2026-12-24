// src/wm/command.rs — any window manager that can print window IDs

use super::WindowManager;
use crate::config::Config;
use log::warn;
use std::collections::HashSet;
use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const CACHE: Duration = Duration::from_millis(250);
const TIMEOUT: Duration = Duration::from_millis(500);

pub struct CommandWm {
    list_visible: String,
    list_floating: Option<String>,
    visible: Option<HashSet<u32>>,
    visible_at: Option<Instant>,
    floating: HashSet<u32>,
    floating_at: Option<Instant>,
    floating_every: Duration,
}

impl CommandWm {
    pub fn new(cfg: &Config) -> Option<Self> {
        let cmd = cfg.wm_command.as_ref()?;
        Some(Self {
            list_visible: cmd.list_visible.clone(),
            list_floating: cmd.list_floating.clone(),
            visible: None,
            visible_at: None,
            floating: HashSet::new(),
            floating_at: None,
            floating_every: Duration::from_millis(
                cfg.poll_millis * cfg.aerospace_refresh_cycles as u64,
            ),
        })
    }
}

/// Run `script` with sh and parse one window ID per line.
/// None on failure, non-zero exit or timeout.
fn query(script: &str) -> Option<HashSet<u32>> {
    let mut child = Command::new("/bin/sh")
        .args(["-c", script])
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| warn!("could not run '{script}': {e}"))
        .ok()?;

    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() < TIMEOUT => thread::sleep(Duration::from_millis(2)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                warn!("'{script}' timed out or could not be waited on");
                return None;
            }
        }
    };
    if !status.success() {
        warn!("'{script}' exited with {status}");
        return None;
    }

    let mut text = String::new();
    child.stdout.take()?.read_to_string(&mut text).ok()?;
    Some(text.lines().filter_map(|l| l.trim().parse().ok()).collect())
}

impl WindowManager for CommandWm {
    fn refresh_if_due(&mut self) {
        let Some(script) = &self.list_floating else { return };
        if self.floating_at.map_or(true, |t| t.elapsed() >= self.floating_every) {
            self.floating = query(script).unwrap_or_default();
            self.floating_at = Some(Instant::now());
        }
    }

    fn invalidate(&mut self) {
        self.visible_at = None;
        self.floating_at = None;
    }

    fn is_visible(&mut self, id: u32) -> bool {
        if self.visible_at.map_or(true, |t| t.elapsed() >= CACHE) {
            return self.is_visible_fresh(id);
        }
        self.visible.as_ref().is_some_and(|set| set.contains(&id))
    }

    fn is_visible_fresh(&mut self, id: u32) -> bool {
        self.visible = query(&self.list_visible);
        self.visible_at = Some(Instant::now());
        // Fails closed: if the query fails, nothing is raised.
        self.visible.as_ref().is_some_and(|set| set.contains(&id))
    }

    fn is_floating(&self, id: u32) -> bool {
        self.floating.contains(&id)
    }
}

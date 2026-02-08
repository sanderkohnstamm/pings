use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use crate::ping;

const MAX_HISTORY: usize = 60;
const PING_INTERVAL: Duration = Duration::from_millis(1500);

#[derive(Serialize, Deserialize, Clone)]
pub struct HostConfig {
    pub address: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ssh_user: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ssh_password: Option<String>,
}

pub struct PingStats {
    pub current: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub sum: f64,
    pub success_count: u64,
    pub total_count: u64,
    pub history: VecDeque<Option<f64>>,
}

impl PingStats {
    pub fn new() -> Self {
        Self {
            current: None,
            min: None,
            max: None,
            sum: 0.0,
            success_count: 0,
            total_count: 0,
            history: VecDeque::with_capacity(MAX_HISTORY),
        }
    }

    pub fn avg(&self) -> Option<f64> {
        if self.success_count > 0 {
            Some(self.sum / self.success_count as f64)
        } else {
            None
        }
    }

    pub fn loss_pct(&self) -> f64 {
        if self.total_count > 0 {
            ((self.total_count - self.success_count) as f64 / self.total_count as f64) * 100.0
        } else {
            0.0
        }
    }

    pub fn update(&mut self, rtt: Option<f64>) {
        self.total_count += 1;
        self.current = rtt;
        if let Some(ms) = rtt {
            self.success_count += 1;
            self.sum += ms;
            self.min = Some(self.min.map_or(ms, |m: f64| m.min(ms)));
            self.max = Some(self.max.map_or(ms, |m: f64| m.max(ms)));
        }
        if self.history.len() >= MAX_HISTORY {
            self.history.pop_front();
        }
        self.history.push_back(rtt);
    }

    pub fn is_up(&self) -> bool {
        self.current.is_some()
    }

    pub fn sparkline_data(&self) -> Vec<u64> {
        self.history
            .iter()
            .map(|v| v.map_or(0, |ms| (ms * 10.0) as u64))
            .collect()
    }
}

pub struct HostEntry {
    pub config: HostConfig,
    pub stats: PingStats,
    task: Option<JoinHandle<()>>,
}

impl HostEntry {
    pub fn new(config: HostConfig) -> Self {
        Self {
            config,
            stats: PingStats::new(),
            task: None,
        }
    }

    pub fn display_name(&self) -> String {
        if let Some(ref label) = self.config.label {
            format!("{} ({})", self.config.address, label)
        } else {
            self.config.address.clone()
        }
    }
}

#[derive(PartialEq)]
pub enum InputMode {
    Normal,
    AddingHost,
    SettingSshUser,
    SettingSshPassword,
}

pub struct PingUpdate {
    pub address: String,
    pub rtt: Option<f64>,
}

pub struct App {
    pub hosts: Vec<HostEntry>,
    pub selected: usize,
    pub mode: InputMode,
    pub input: String,
    pub cursor: usize,
    pub should_quit: bool,
    pub should_ssh: Option<(String, String, Option<String>)>,
    pub ssh_after_user: bool,
    ping_tx: mpsc::UnboundedSender<PingUpdate>,
}

impl App {
    pub fn new(ping_tx: mpsc::UnboundedSender<PingUpdate>) -> Self {
        Self {
            hosts: Vec::new(),
            selected: 0,
            mode: InputMode::Normal,
            input: String::new(),
            cursor: 0,
            should_quit: false,
            should_ssh: None,
            ssh_after_user: false,
            ping_tx,
        }
    }

    fn config_path() -> PathBuf {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        let dir = home.join(".config").join("pings");
        std::fs::create_dir_all(&dir).ok();
        dir.join("hosts.json")
    }

    pub fn load_config(&mut self) {
        let path = Self::config_path();
        if let Ok(data) = std::fs::read_to_string(&path) {
            if let Ok(configs) = serde_json::from_str::<Vec<HostConfig>>(&data) {
                for config in configs {
                    self.hosts.push(HostEntry::new(config));
                }
            }
        }
    }

    pub fn save_config(&self) {
        let configs: Vec<&HostConfig> = self.hosts.iter().map(|h| &h.config).collect();
        if let Ok(json) = serde_json::to_string_pretty(&configs) {
            let path = Self::config_path();
            std::fs::write(path, json).ok();
        }
    }

    pub fn start_ping(&mut self, index: usize) {
        let tx = self.ping_tx.clone();
        let address = self.hosts[index].config.address.clone();
        let handle = tokio::spawn(async move {
            loop {
                let rtt = ping::ping_once(&address).await;
                if tx
                    .send(PingUpdate {
                        address: address.clone(),
                        rtt,
                    })
                    .is_err()
                {
                    break;
                }
                tokio::time::sleep(PING_INTERVAL).await;
            }
        });
        self.hosts[index].task = Some(handle);
    }

    pub fn stop_ping(&mut self, index: usize) {
        if let Some(handle) = self.hosts[index].task.take() {
            handle.abort();
        }
    }

    pub fn start_all_pings(&mut self) {
        for i in 0..self.hosts.len() {
            self.start_ping(i);
        }
    }

    pub fn stop_all_pings(&mut self) {
        for i in 0..self.hosts.len() {
            self.stop_ping(i);
        }
    }

    pub fn update_ping(&mut self, update: PingUpdate) {
        if let Some(host) = self
            .hosts
            .iter_mut()
            .find(|h| h.config.address == update.address)
        {
            host.stats.update(update.rtt);
        }
    }

    pub fn add_host(&mut self, address: &str) {
        let address = address.trim().to_string();
        if address.is_empty() || self.hosts.iter().any(|h| h.config.address == address) {
            return;
        }
        let config = HostConfig {
            address,
            label: None,
            ssh_user: None,
            ssh_password: None,
        };
        self.hosts.push(HostEntry::new(config));
    }

    pub fn add_host_from_input(&mut self) {
        let input = self.input.trim().to_string();
        if input.is_empty() {
            return;
        }

        let parts: Vec<&str> = input.splitn(2, ' ').collect();
        let first = parts[0];
        let label = parts
            .get(1)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let (ssh_user, address) = if let Some(at_idx) = first.find('@') {
            (
                Some(first[..at_idx].to_string()),
                first[at_idx + 1..].to_string(),
            )
        } else {
            (None, first.to_string())
        };

        if self.hosts.iter().any(|h| h.config.address == address) {
            return;
        }

        let config = HostConfig {
            address,
            label,
            ssh_user,
            ssh_password: None,
        };
        self.hosts.push(HostEntry::new(config));
        let idx = self.hosts.len() - 1;
        self.start_ping(idx);
        self.selected = idx;
        self.save_config();
    }

    pub fn remove_selected(&mut self) {
        if self.hosts.is_empty() {
            return;
        }
        self.stop_ping(self.selected);
        self.hosts.remove(self.selected);
        if self.selected >= self.hosts.len() && self.selected > 0 {
            self.selected -= 1;
        }
        self.save_config();
    }

    pub fn set_ssh_user_from_input(&mut self) {
        let user = self.input.trim().to_string();
        if !self.hosts.is_empty() && self.selected < self.hosts.len() {
            self.hosts[self.selected].config.ssh_user = if user.is_empty() {
                None
            } else {
                Some(user)
            };
            self.save_config();
        }
    }

    pub fn initiate_ssh(&mut self) {
        if self.hosts.is_empty() || self.selected >= self.hosts.len() {
            return;
        }
        let host = &self.hosts[self.selected];
        if let Some(ref user) = host.config.ssh_user {
            self.should_ssh = Some((
                host.config.address.clone(),
                user.clone(),
                host.config.ssh_password.clone(),
            ));
        } else {
            self.mode = InputMode::SettingSshUser;
            self.input.clear();
            self.cursor = 0;
            self.ssh_after_user = true;
        }
    }

    pub fn enter_ssh_password_mode(&mut self) {
        if self.hosts.is_empty() || self.selected >= self.hosts.len() {
            return;
        }
        self.mode = InputMode::SettingSshPassword;
        self.input = self.hosts[self.selected]
            .config
            .ssh_password
            .clone()
            .unwrap_or_default();
        self.cursor = self.input.len();
    }

    pub fn set_ssh_password_from_input(&mut self) {
        let password = self.input.trim().to_string();
        if !self.hosts.is_empty() && self.selected < self.hosts.len() {
            self.hosts[self.selected].config.ssh_password = if password.is_empty() {
                None
            } else {
                Some(password)
            };
            self.save_config();
        }
    }

    pub fn select_next(&mut self) {
        if !self.hosts.is_empty() {
            self.selected = (self.selected + 1).min(self.hosts.len() - 1);
        }
    }

    pub fn select_prev(&mut self) {
        if self.selected > 0 {
            self.selected -= 1;
        }
    }

    pub fn enter_add_mode(&mut self) {
        self.mode = InputMode::AddingHost;
        self.input.clear();
        self.cursor = 0;
    }

    pub fn enter_ssh_user_mode(&mut self) {
        if self.hosts.is_empty() || self.selected >= self.hosts.len() {
            return;
        }
        self.mode = InputMode::SettingSshUser;
        self.input = self.hosts[self.selected]
            .config
            .ssh_user
            .clone()
            .unwrap_or_default();
        self.cursor = self.input.len();
        self.ssh_after_user = false;
    }

    pub fn cancel_input(&mut self) {
        self.mode = InputMode::Normal;
        self.input.clear();
        self.cursor = 0;
        self.ssh_after_user = false;
    }

    pub fn input_char(&mut self, c: char) {
        self.input.insert(self.cursor, c);
        self.cursor += c.len_utf8();
    }

    pub fn input_backspace(&mut self) {
        if self.cursor > 0 {
            let prev = self.input[..self.cursor]
                .char_indices()
                .last()
                .map(|(i, _)| i)
                .unwrap_or(0);
            self.input.remove(prev);
            self.cursor = prev;
        }
    }

    pub fn input_delete(&mut self) {
        if self.cursor < self.input.len() {
            self.input.remove(self.cursor);
        }
    }

    pub fn input_move_left(&mut self) {
        if self.cursor > 0 {
            self.cursor = self.input[..self.cursor]
                .char_indices()
                .last()
                .map(|(i, _)| i)
                .unwrap_or(0);
        }
    }

    pub fn input_move_right(&mut self) {
        if self.cursor < self.input.len() {
            self.cursor +=
                self.input[self.cursor..].chars().next().map_or(0, |c| c.len_utf8());
        }
    }

    pub fn input_home(&mut self) {
        self.cursor = 0;
    }

    pub fn input_end(&mut self) {
        self.cursor = self.input.len();
    }
}

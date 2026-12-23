//! Scheduled GitHub backup of the full local export.

use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use chrono::{
    DateTime, Datelike, Duration as ChronoDuration, Local, LocalResult, NaiveDate, NaiveTime,
    TimeZone, Utc, Weekday,
};
use eframe::egui::Context;
use pcc_core::{AppConfig, AppPaths, GitHubBackupSchedule};
use pcc_integrations::{
    GithubBackupOutcome, GithubBackupRequest, clear_github_backup_token, load_github_backup_token,
    parse_github_repository, store_github_backup_token, upload_github_backup,
};

use crate::app::PccApp;
use crate::data_export;
use crate::sound::SoundEffect;
use crate::state::{GithubBackupJob, ToastKind, Workspace};

const RETRY_BACKOFF: Duration = Duration::from_secs(10 * 60);
const SCHEDULE_POLL: Duration = Duration::from_secs(20);

impl PccApp {
    /// Load the saved token from the OS keyring once, or use a session token.
    pub(crate) fn ensure_github_backup_token(&mut self) -> Result<Option<String>, String> {
        if let Some(token) = &self.github_backup.token {
            return Ok(Some(token.clone()));
        }
        if self.github_backup.token_checked {
            return Ok(None);
        }
        self.github_backup.token_checked = true;
        match load_github_backup_token() {
            Ok(Some(token)) => {
                self.github_backup.token = Some(token.clone());
                self.github_backup.token_in_keyring = true;
                Ok(Some(token))
            }
            Ok(None) => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }

    pub(crate) fn save_github_backup_token(&mut self) {
        let token = self.github_backup.token_input.trim().to_owned();
        if token.is_empty() {
            self.toast(ToastKind::Error, "Enter a GitHub token first.");
            return;
        }
        match store_github_backup_token(&token) {
            Ok(()) => {
                self.github_backup.token = Some(token);
                self.github_backup.token_in_keyring = true;
                self.github_backup.token_checked = true;
                self.github_backup.token_input.clear();
                self.github_backup.last_error = None;
                self.toast(
                    ToastKind::Success,
                    "GitHub backup token saved in the OS keyring.",
                );
            }
            Err(error) => {
                // Keep it for this session so backups still work when the keyring is locked.
                self.github_backup.token = Some(token);
                self.github_backup.token_in_keyring = false;
                self.github_backup.token_checked = true;
                self.github_backup.token_input.clear();
                self.toast(
                    ToastKind::Error,
                    format!("Token is for this session only: {error}"),
                );
            }
        }
    }

    pub(crate) fn clear_github_backup_token(&mut self) {
        let result = clear_github_backup_token();
        self.github_backup.token = None;
        self.github_backup.token_in_keyring = false;
        self.github_backup.token_checked = true;
        self.github_backup.token_input.clear();
        self.github_backup.last_error = None;
        match result {
            Ok(()) => self.toast(ToastKind::Success, "GitHub backup token cleared."),
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    /// Start a manual or scheduled backup on a worker thread.
    pub(crate) fn start_github_backup(&mut self, ctx: &Context) {
        if self.github_backup.job.is_some() {
            self.toast(ToastKind::Info, "A GitHub backup is already running.");
            return;
        }
        let repository = self.config.github_backup.repository.trim().to_owned();
        if repository.is_empty() {
            let message = "Add a GitHub repository (owner/repo) first.".to_owned();
            self.github_backup.last_error = Some(message.clone());
            self.github_backup.last_attempt = Some(Instant::now());
            self.toast(ToastKind::Error, message);
            return;
        }
        if let Err(error) = parse_github_repository(&repository) {
            let message = error.to_string();
            self.github_backup.last_error = Some(message.clone());
            self.github_backup.last_attempt = Some(Instant::now());
            self.toast(ToastKind::Error, message);
            return;
        }
        let token = match self.ensure_github_backup_token() {
            Ok(Some(token)) => token,
            Ok(None) => {
                let message = "Add a GitHub token in Settings → GitHub backup.".to_owned();
                self.github_backup.last_error = Some(message.clone());
                self.github_backup.last_attempt = Some(Instant::now());
                self.toast(ToastKind::Error, message);
                return;
            }
            Err(error) => {
                self.github_backup.last_error = Some(error.clone());
                self.github_backup.last_attempt = Some(Instant::now());
                self.toast(ToastKind::Error, error);
                return;
            }
        };
        let paths = self.paths.clone();
        let config = self.config.clone();
        let (sender, receiver) = mpsc::channel();
        let repaint = ctx.clone();
        let handle = thread::Builder::new()
            .name("pcc-github-backup".to_owned())
            .spawn(move || {
                let result =
                    run_github_backup(&paths, &config, &token).map_err(|error| error.to_string());
                let _ = sender.send(result);
                repaint.request_repaint();
            });
        match handle {
            Ok(handle) => {
                self.github_backup.job = Some(GithubBackupJob {
                    receiver,
                    handle: Some(handle),
                });
                self.github_backup.last_error = None;
                self.toast(ToastKind::Info, "GitHub backup started…");
            }
            Err(error) => {
                let message = format!("Could not start the GitHub backup: {error}");
                self.github_backup.last_error = Some(message.clone());
                self.toast(ToastKind::Error, message);
            }
        }
    }

    pub(crate) fn poll_github_backup(&mut self, ctx: &Context) {
        let result = match self
            .github_backup
            .job
            .as_ref()
            .map(|job| job.receiver.try_recv())
        {
            Some(Ok(result)) => Some(result),
            Some(Err(mpsc::TryRecvError::Disconnected)) => Some(Err(
                "The GitHub backup worker stopped unexpectedly.".to_owned(),
            )),
            _ => None,
        };
        if let Some(result) = result {
            if let Some(job) = self.github_backup.job.take()
                && let Some(handle) = job.handle
            {
                let _ = handle.join();
            }
            self.github_backup.last_attempt = Some(Instant::now());
            match result {
                Ok(outcome) => {
                    let now = Utc::now().to_rfc3339();
                    self.config.github_backup.last_success_at = now;
                    self.config.github_backup.last_commit_sha = outcome.commit_sha.clone();
                    self.github_backup.last_error = None;
                    self.mark_config_dirty();
                    self.play_sound(SoundEffect::Success);
                    let short = outcome.commit_sha.chars().take(7).collect::<String>();
                    self.toast(
                        ToastKind::Success,
                        format!(
                            "GitHub backup committed: {}/{} @ {short}",
                            outcome.owner, outcome.repository
                        ),
                    );
                    ctx.request_repaint();
                }
                Err(error) => {
                    self.github_backup.last_error = Some(error.clone());
                    self.toast(ToastKind::Error, error);
                }
            }
        } else if self.github_backup.job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(150));
        }
    }

    /// Check the window-local schedule. The app must be open and will try again
    /// after a failure following a backoff.
    pub(crate) fn check_github_backup(&mut self, ctx: &Context) {
        if let Some(last) = self.github_backup.last_check
            && last.elapsed() < SCHEDULE_POLL
        {
            return;
        }
        self.github_backup.last_check = Some(Instant::now());
        let config = &self.config.github_backup;
        if self.github_backup.job.is_some()
            || !config.enabled
            || config.schedule == GitHubBackupSchedule::Manual
        {
            return;
        }
        if let Some(last) = self.github_backup.last_attempt
            && self.github_backup.last_error.is_some()
            && last.elapsed() < RETRY_BACKOFF
        {
            return;
        }
        let due = match parse_last_success(&config.last_success_at) {
            Some(last) => {
                Utc::now()
                    >= next_due_after(last, config.schedule, config.time_minute, config.weekday)
            }
            None => true,
        };
        if due {
            self.start_github_backup(ctx);
        }
    }

    /// Next scheduled attempt in UTC, or `None` without an automatic schedule.
    pub(crate) fn next_github_backup_at(&self) -> Option<DateTime<Utc>> {
        let config = &self.config.github_backup;
        if !config.enabled || config.schedule == GitHubBackupSchedule::Manual {
            return None;
        }
        match parse_last_success(&config.last_success_at) {
            Some(last) => Some(next_due_after(
                last,
                config.schedule,
                config.time_minute,
                config.weekday,
            )),
            None => Some(Utc::now()),
        }
    }
}

fn parse_last_success(value: &str) -> Option<DateTime<Utc>> {
    if value.trim().is_empty() {
        return None;
    }
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|value| value.with_timezone(&Utc))
}

/// Next automatic run after a successful backup. Manual returns a far-future
/// sentinel because it is never scheduled.
fn next_due_after(
    last: DateTime<Utc>,
    schedule: GitHubBackupSchedule,
    time_minute: u16,
    weekday: u8,
) -> DateTime<Utc> {
    match schedule {
        GitHubBackupSchedule::Manual => last + ChronoDuration::days(3650),
        GitHubBackupSchedule::Hourly => last + ChronoDuration::hours(1),
        GitHubBackupSchedule::Daily => {
            let local_last = last.with_timezone(&Local);
            let mut date = local_last.date_naive();
            for _ in 0..4 {
                if let Some(candidate) = local_at(date, time_minute)
                    && candidate > last
                {
                    return candidate;
                }
                date += ChronoDuration::days(1);
            }
            last + ChronoDuration::days(1)
        }
        GitHubBackupSchedule::Weekly => {
            let local_last = last.with_timezone(&Local);
            let current = local_last.date_naive();
            let target = weekday_from_index(weekday);
            let delta = (i64::from(target.num_days_from_monday()) + 7
                - i64::from(current.weekday().num_days_from_monday()))
                % 7;
            let mut date = current + ChronoDuration::days(delta);
            for _ in 0..3 {
                if let Some(candidate) = local_at(date, time_minute)
                    && candidate > last
                {
                    return candidate;
                }
                date += ChronoDuration::days(7);
            }
            last + ChronoDuration::days(7)
        }
    }
}

fn weekday_from_index(index: u8) -> Weekday {
    match index.min(6) {
        0 => Weekday::Mon,
        1 => Weekday::Tue,
        2 => Weekday::Wed,
        3 => Weekday::Thu,
        4 => Weekday::Fri,
        5 => Weekday::Sat,
        _ => Weekday::Sun,
    }
}

fn local_at(date: NaiveDate, time_minute: u16) -> Option<DateTime<Utc>> {
    let hour = u32::from(time_minute / 60).min(23);
    let minute = u32::from(time_minute % 60).min(59);
    let naive = date.and_time(NaiveTime::from_hms_opt(hour, minute, 0)?);
    match Local.from_local_datetime(&naive) {
        LocalResult::Single(value) => Some(value.with_timezone(&Utc)),
        LocalResult::Ambiguous(first, second) => Some(first.min(second).with_timezone(&Utc)),
        LocalResult::None => None,
    }
}

fn run_github_backup(
    paths: &AppPaths,
    config: &AppConfig,
    token: &str,
) -> pcc_core::Result<GithubBackupOutcome> {
    let workspace = Workspace::open(paths)?;
    let bundle = data_export::build_bundle(&workspace, config, paths)?;
    let backup_json = serde_json::to_vec_pretty(&bundle).map_err(|error| {
        pcc_core::PccError::Database(format!("Serialize GitHub backup: {error}"))
    })?;
    let attachments = data_export::attachments_archive(paths)?;
    let exported_at = Utc::now().to_rfc3339();
    let request = GithubBackupRequest {
        repository: config.github_backup.repository.clone(),
        branch: config.github_backup.branch.clone(),
        token: token.to_owned(),
        backup_json,
        attachments_archive: attachments,
        app_version: env!("CARGO_PKG_VERSION").to_owned(),
        exported_at,
    };
    upload_github_backup(&request)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local_utc(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> DateTime<Utc> {
        Local
            .with_ymd_and_hms(year, month, day, hour, minute, 0)
            .single()
            .expect("local test time")
            .with_timezone(&Utc)
    }

    #[test]
    fn hourly_and_daily_schedules_advance_from_the_last_success() {
        let last = local_utc(2026, 12, 23, 20, 0);
        assert_eq!(
            next_due_after(last, GitHubBackupSchedule::Hourly, 0, 0),
            last + ChronoDuration::hours(1)
        );
        let daily = next_due_after(last, GitHubBackupSchedule::Daily, 21 * 60, 0);
        assert_eq!(daily, local_utc(2026, 12, 23, 21, 0));
        let after_today = next_due_after(
            local_utc(2026, 12, 23, 22, 0),
            GitHubBackupSchedule::Daily,
            21 * 60,
            0,
        );
        assert_eq!(after_today, local_utc(2026, 12, 24, 21, 0));
    }

    #[test]
    fn weekly_schedule_targets_the_configured_weekday() {
        let last = local_utc(2026, 12, 23, 10, 0); // Wednesday
        let next = next_due_after(last, GitHubBackupSchedule::Weekly, 9 * 60, 4); // Friday
        assert_eq!(next, local_utc(2026, 12, 25, 9, 0));
        let next_week = next_due_after(next, GitHubBackupSchedule::Weekly, 9 * 60, 4);
        assert_eq!(next_week, local_utc(2027, 1, 1, 9, 0));
    }
}

//! Nexyra Passw — native desktop user interface, implemented entirely in Rust.
//! No embedded web server, webview, JavaScript, or cross-language application code.
//! A native GUI does not substitute for cryptographic security review.
use eframe::egui::{self, Align, Color32, RichText, Vec2, Stroke};
mod typography;
use nexyra_vault::{create_factor_file, default_db, hardware, initialized, new_factor_destination, Session, DEFAULT_RECOVERY_KEY_NAME};
use rfd::FileDialog;
use sha2::{Digest, Sha256};
use std::{path::{Path, PathBuf}, time::{Duration, Instant}};
use zeroize::Zeroize;

// Branded N blue/cyan accents, deep violet matte surfaces, white copy.
// No gradient, shine, animated glow or translucency in the desktop UI.
const BLUE: Color32 = typography::ACCENT;
const DEEP: Color32 = typography::MATTE_HEADER;
const PINK: Color32 = typography::WARNING;
const LIGHT: Color32 = typography::MATTE_BG;
const PANEL: Color32 = typography::MATTE_PANEL;
const INK: Color32 = typography::INK;
const MUTED: Color32 = typography::MUTED;
const BORDER: Color32 = typography::MATTE_BORDER;
const DANGER: Color32 = typography::WARNING;
const SUCCESS: Color32 = typography::SUCCESS;
const LOCK_AFTER: Duration = Duration::from_secs(20 * 60);
const CLIPBOARD_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug)]
enum Action {
    Create,
    Unlock,
    Lock,
    Generate,
    Copy(String, bool),
    Rotate(String),
    Commit(String),
    Discard(String),
    Delete(String),
    ChangeMaster,
    ChangeFactor,
    HardwareEnroll,
    HardwareRevoke,
    RefreshHardware,
    RequestDeviceAccess,
    WizardNext,
    WizardBack,
    WizardChooseBackup,
    PickRecovery,
    PickNewRecovery,
}

struct NexyraApp {
    factor: String,
    master: String,
    master_again: String,
    old_master: String,
    new_master: String,
    new_master_again: String,
    new_factor: String,
    url: String,
    manual_candidate: String,
    use_manual_candidate: bool,
    newline: bool,
    use_hardware: bool,
    new_factor_auto_create: bool,
    session: Option<Session>,
    notice: String,
    error: String,
    tab: usize,
    delete_target: Option<String>,
    delete_phrase: String,
    verified_site_change: bool,
    verified_site_target: Option<String>,
    recovery_backup_confirmed: bool,
    revoke_confirmed: bool,
    hardware_status: Option<hardware::HardwareStatus>,
    clipboard_digest: Option<([u8; 32], Instant)>,
    last_activity: Instant,
    brand_wordmark: Option<egui::TextureHandle>,
    wizard_step: usize,
    wizard_enable_device: bool,
    wizard_backup_path: Option<PathBuf>,
    wizard_backup_created: bool,
}

impl Default for NexyraApp {
    fn default() -> Self {
        Self {
            factor: String::new(), master: String::new(), master_again: String::new(),
            old_master: String::new(), new_master: String::new(), new_master_again: String::new(),
            new_factor: String::new(), url: String::new(), manual_candidate: String::new(),
            use_manual_candidate: false, newline: false,
            use_hardware: hardware::metadata_path(&default_db()).is_file(),
            new_factor_auto_create: true, session: None,
            notice: String::new(), error: String::new(), tab: 0, delete_target: None,
            delete_phrase: String::new(), verified_site_change: false,
            verified_site_target: None,
            recovery_backup_confirmed: false, revoke_confirmed: false,
            hardware_status: None, clipboard_digest: None, last_activity: Instant::now(),
            brand_wordmark: None,
            wizard_step: 0, wizard_enable_device: false,
            wizard_backup_path: None, wizard_backup_created: false,
        }
    }
}

impl NexyraApp {
    fn db(&self) -> PathBuf { default_db() }
    fn factor(&self) -> &Path { Path::new(&self.factor) }
    fn reset_entry_sensitive(&mut self) {
        self.manual_candidate.zeroize();
        self.old_master.zeroize();
        self.new_master.zeroize();
        self.new_master_again.zeroize();
        self.delete_phrase.zeroize();
    }
    fn clear_auth_input(&mut self) {
        self.master.zeroize();
        self.master_again.zeroize();
        self.reset_entry_sensitive();
    }
    fn lock(&mut self) {
        self.clear_owned_clipboard();
        self.session = None;
        self.clear_auth_input();
        self.delete_target = None;
        self.use_manual_candidate = false;
        self.verified_site_change = false;
        self.verified_site_target = None;
        self.last_activity = Instant::now();
    }
    fn copy_secret(&mut self, url: &str, pending: bool) -> Result<(), String> {
        let s = self.session.as_ref().ok_or("Vault locked")?;
        let secret = if pending { s.pending(url) } else { s.get(url) }
            .ok_or("No matching saved password")?;
        let mut clipboard = arboard::Clipboard::new().map_err(|_|"System clipboard is unavailable")?;
        clipboard.set_text(secret.as_str()).map_err(|_|"Could not write system clipboard")?;
        let digest: [u8; 32] = Sha256::digest(secret.as_bytes()).into();
        self.clipboard_digest = Some((digest, Instant::now()));
        self.notice = "Copied the real password (not the bullets). Clipboard expires after 15 seconds if unchanged.".into();
        Ok(())
    }
    fn clear_owned_clipboard(&mut self) {
        if let Some((digest, _)) = self.clipboard_digest.take() {
            if let Ok(mut clipboard) = arboard::Clipboard::new() {
                if let Ok(current) = clipboard.get_text() {
                    let present: [u8;32] = Sha256::digest(current.as_bytes()).into();
                    if present == digest { let _ = clipboard.set_text(String::new()); }
                }
            }
        }
    }
    fn expire_clipboard(&mut self) {
        if let Some((digest, when)) = self.clipboard_digest {
            if when.elapsed() >= CLIPBOARD_TIMEOUT {
                if let Ok(mut clipboard) = arboard::Clipboard::new() {
                    if let Ok(current) = clipboard.get_text() {
                        let current_digest: [u8;32] = Sha256::digest(current.as_bytes()).into();
                        if current_digest == digest { let _ = clipboard.set_text(String::new()); }
                    }
                }
                self.clipboard_digest = None;
            }
        }
    }
    fn process(&mut self, action: Action) {
        let keep_setup_input = matches!(action, Action::WizardNext | Action::WizardBack | Action::WizardChooseBackup | Action::RefreshHardware | Action::RequestDeviceAccess);
        self.error.clear(); self.notice.clear();
        let result: Result<(), String> = (|| match action {
            Action::WizardNext => {
                match self.wizard_step {
                    0 => self.wizard_step = 1,
                    1 => {
                        if self.master != self.master_again { return Err("The passwords do not match. Please try again.".into()); }
                        if self.master.chars().count() < 14 || self.master.len() > 4096 {
                            return Err("Choose a master password with at least 14 characters.".into());
                        }
                        self.wizard_step = 2;
                    }
                    2 => {
                        if self.wizard_backup_path.is_none() { return Err("First choose where to save your recovery backup.".into()); }
                        if !self.recovery_backup_confirmed { return Err("Confirm that you'll keep the backup in a separate, safe place.".into()); }
                        let info = hardware::status(&self.db());
                        self.wizard_enable_device = info.provider_reachable && !info.enrolled;
                        self.hardware_status = Some(info);
                        self.wizard_step = 3;
                    }
                    _ => {}
                }
                Ok(())
            }
            Action::WizardBack => {
                if self.wizard_step > 0 { self.wizard_step -= 1; }
                Ok(())
            }
            Action::WizardChooseBackup => {
                if let Some(path) = FileDialog::new()
                    .set_title("SAVE YOUR NEXYRA RECOVERY BACKUP")
                    .set_file_name(DEFAULT_RECOVERY_KEY_NAME)
                    .save_file() {
                    let destination = new_factor_destination(&path).map_err(|_| "Choose a new file in a safe location. Existing files cannot be replaced.".to_string())?;
                    if self.db().parent() == destination.parent() {
                        return Err("Choose a separate location for the recovery backup.".into());
                    }
                    self.wizard_backup_path = Some(destination);
                    self.wizard_backup_created = false;
                    self.factor.clear();
                    self.recovery_backup_confirmed = false;
                    self.notice = "Recovery backup location selected. Nothing has been overwritten.".into();
                }
                Ok(())
            }
            Action::PickRecovery => {
                if let Some(path) = FileDialog::new().set_title("CHOOSE YOUR NEXYRA RECOVERY KEY").pick_file() {
                    self.factor = path.to_string_lossy().into_owned();
                    self.use_hardware = false;
                    self.notice = "Recovery key selected. Enter your master password to unlock.".into();
                }
                Ok(())
            }
            Action::PickNewRecovery => {
                if let Some(path) = FileDialog::new().set_title("SAVE A NEW RECOVERY KEY")
                    .set_file_name(DEFAULT_RECOVERY_KEY_NAME).save_file() {
                    let destination = new_factor_destination(&path)
                        .map_err(|_| "Please choose a new recovery-key filename; existing files are never overwritten.".to_string())?;
                    self.new_factor = destination.to_string_lossy().into_owned();
                    self.notice = "New recovery location selected. Confirm the change to create it.".into();
                }
                Ok(())
            }
            Action::Create => {
                if self.wizard_step != 3 { return Err("Complete the setup steps first.".into()); }
                let db = self.db();
                if initialized(&db) {
                    return Err("Your vault already exists. Unlock it with your original password and recovery key.".into());
                }
                if self.master != self.master_again { return Err("The passwords do not match.".into()); }
                if self.master.chars().count() < 14 || self.master.len() > 4096 {
                    return Err("Choose a master password with at least 14 characters.".into());
                }
                let factor_path = self.wizard_backup_path.clone().ok_or("Save a recovery backup first.")?;
                if !self.recovery_backup_confirmed { return Err("Confirm your separate recovery backup before finishing setup.".into()); }
                if !self.wizard_backup_created {
                    create_factor_file(&factor_path).map_err(|e| format!("Unable to create a new recovery backup: {e}"))?;
                    self.wizard_backup_created = true;
                }
                let enroll_pw = if self.wizard_enable_device { Some(self.master.clone()) } else { None };
                let master = std::mem::take(&mut self.master);
                let session = Session::create(db, master, &factor_path).map_err(|e| {
                    format!("Vault setup did not finish. Keep the recovery backup you saved; it was not overwritten. Details: {e}")
                })?;
                self.factor = factor_path.to_string_lossy().into_owned();
                self.session = Some(session);
                self.master_again.zeroize();
                self.tab = 0;
                self.wizard_step = 4;
                self.use_hardware = false;
                self.notice = "You're ready! Add your first password or browse the vault.".into();
                if let Some(pw) = enroll_pw {
                    let result = self.session.as_ref().ok_or("Vault unavailable")?.enroll_hardware(pw, &factor_path);
                    match result {
                        Ok(()) => { self.use_hardware = true; self.notice = "Setup complete. Device protection is on; keep your separate recovery backup.".into(); }
                        Err(_) => { self.error = "Vault created, but device protection could not be enabled. Your recovery backup still works. You can retry later in Settings.".into(); }
                    }
                }
                self.hardware_status = Some(hardware::status(&self.db()));
                Ok(())
            }
            Action::Unlock => {
                let master = std::mem::take(&mut self.master);
                let db = self.db();
                if !self.use_hardware && self.factor.is_empty() { return Err("Choose your recovery key to unlock, or use device protection.".into()); }
                let s = if self.use_hardware { Session::unlock_hardware(db, master) }
                    else { Session::unlock(db, master, self.factor()) };
                self.session = Some(s.map_err(|e| e.to_string())?);
                self.notice = "Welcome back. Your vault is unlocked.".into();
                self.tab = 0;
                Ok(())
            }
            Action::Lock => {self.lock(); self.notice = "Vault locked.".into(); Ok(())}
            Action::Generate => {
                let url = self.url.trim().to_string();
                self.session.as_mut().ok_or("Vault locked")?
                    .generate(&url, self.newline).map_err(|e|e.to_string())?;
                self.url.clear();
                self.copy_secret(&url, false)?;
                self.notice = "Password saved and copied. Paste it into the website.".into();
                Ok(())
            }
            Action::Copy(url,pending) => self.copy_secret(&url, pending),
            Action::Rotate(url) => {
                let manual = if self.use_manual_candidate { Some(self.manual_candidate.as_str()) } else { None };
                self.session.as_mut().ok_or("Vault locked")?
                    .begin_rotation(&url,self.newline,manual).map_err(|e|e.to_string())?;
                self.manual_candidate.zeroize();
                self.verified_site_change = false;
                self.verified_site_target = None;
                self.copy_secret(&url, true)?;
                self.notice = "New password copied. Change it on the website, then confirm it works here.".into();
                self.tab = 0;
                Ok(())
            }
            Action::Commit(url) => {
                if !self.verified_site_change || self.verified_site_target.as_deref() != Some(url.as_str()) {
                    return Err("First verify the website change for this specific credential".into());
                }
                self.session.as_mut().ok_or("Vault locked")?
                    .finish_rotation(&url,true).map_err(|e|e.to_string())?;
                self.verified_site_change = false;
                self.verified_site_target = None;
                self.notice = "New credential made active. Encrypted backup snapshots may contain the old value.".into();
                Ok(())
            }
            Action::Discard(url) => {
                self.session.as_mut().ok_or("Vault locked")?
                    .finish_rotation(&url,false).map_err(|e|e.to_string())?;
                self.verified_site_change = false;
                self.verified_site_target = None;
                self.notice = "Candidate discarded. Original password remains active.".into();
                Ok(())
            }
            Action::Delete(url) => {
                if self.delete_phrase != "DELETE" { return Err("Type DELETE in the confirmation field".into()); }
                self.session.as_mut().ok_or("Vault locked")?
                    .delete(&url).map_err(|e|e.to_string())?;
                self.delete_target = None; self.delete_phrase.zeroize();
                self.notice = "Removed from the live encrypted vault. Encrypted backups may still hold prior values.".into();
                Ok(())
            }
            Action::ChangeMaster => {
                if self.new_master != self.new_master_again { return Err("New master passphrases do not match".into()); }
                let old = std::mem::take(&mut self.old_master);
                let new = std::mem::take(&mut self.new_master);
                let res = if self.use_hardware {
                    self.session.as_mut().ok_or("Vault locked")?
                        .change_master_hardware(old,new)
                } else {
                    let factor = PathBuf::from(&self.factor);
                    self.session.as_mut().ok_or("Vault locked")?
                        .change_master(old,new,&factor)
                };
                self.new_master_again.zeroize();
                res.map_err(|e|e.to_string())?;
                self.notice = "Master passphrase changed. Keep old factors for previous encrypted backups.".into();
                Ok(())
            }
            Action::ChangeFactor => {
                if self.use_hardware { return Err("Revoke hardware enrollment and unlock with the recovery factor before changing factors".into()); }
                if self.new_factor.is_empty() { return Err("Choose where to save a new recovery key first.".into()); }
                let new_path = PathBuf::from(&self.new_factor);
                if self.new_factor_auto_create { create_factor_file(&new_path).map_err(|e|e.to_string())?; }
                let old = std::mem::take(&mut self.old_master);
                let current = PathBuf::from(&self.factor);
                self.session.as_mut().ok_or("Vault locked")?
                    .change_factor(old,&current,&new_path).map_err(|e|e.to_string())?;
                self.factor = self.new_factor.clone(); self.new_factor.clear();
                self.notice = "Recovery factor changed. Store the new key separately and retain the old one for backups.".into();
                Ok(())
            }
            Action::HardwareEnroll => {
                if !self.recovery_backup_confirmed { return Err("Confirm an offline backup of your factor file exists and was tested".into()); }
                let master = std::mem::take(&mut self.old_master);
                let factor = PathBuf::from(&self.factor);
                self.session.as_ref().ok_or("Vault locked")?
                    .enroll_hardware(master,&factor).map_err(|e|e.to_string())?;
                self.hardware_status = Some(hardware::status(&self.db()));
                self.notice = "Device protection is enabled. Keep your recovery backup in a safe place.".into();
                Ok(())
            }
            Action::HardwareRevoke => {
                if !self.revoke_confirmed { return Err("First confirm a working offline recovery factor".into()); }
                self.session.as_ref().ok_or("Vault locked")?
                    .revoke_hardware().map_err(|e|e.to_string())?;
                self.hardware_status = Some(hardware::status(&self.db()));
                self.revoke_confirmed = false;
                self.notice = "Device protection removed. Your recovery backup still works.".into();
                Ok(())
            }
            Action::RefreshHardware => {
                self.hardware_status = Some(hardware::status(&self.db()));
                Ok(())
            }
            Action::RequestDeviceAccess => {
                #[cfg(target_os="linux")]
                {
                    hardware::request_linux_device_access().map_err(|error| error.to_string())?;
                    self.hardware_status = Some(hardware::status(&self.db()));
                    self.notice = "Your computer approved device access. Finish vault setup, then sign out of your computer and back in before enabling device protection. Your recovery backup remains usable.".into();
                }
                #[cfg(not(target_os="linux"))]
                {
                    return Err("Use your operating system's security settings to authorize device protection.".into());
                }
                Ok(())
            }
        })();
        if let Err(e) = result { self.error = e; }
        if !keep_setup_input {
            self.master.zeroize();
            self.master_again.zeroize();
        }
        self.old_master.zeroize();
        self.new_master.zeroize();
        self.new_master_again.zeroize();
        self.last_activity = Instant::now();
    }

    fn header(&mut self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        egui::Frame::new().fill(DEEP).inner_margin(egui::Margin::symmetric(28, 22))
            .corner_radius(egui::CornerRadius::same(16)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    // Original supplied Nexyra vector wordmark, embedded in the Rust binary.
                    if let Some(tex) = &self.brand_wordmark {
                        ui.image((tex.id(), Vec2::new(260.0, 54.0)));
                    }
                    ui.add_space(18.0);
                    ui.vertical(|ui| {
                        typography::title_label(ui, "PASSW GENERATOR", Color32::WHITE);
                        ui.label(RichText::new("YOUR PASSWORDS. YOUR CONTROL.").size(19.0)
                            .color(MUTED));
                    });
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if self.session.is_some() && ui.add(
                            egui::Button::new(RichText::new("LOCK VAULT").color(Color32::WHITE).strong())
                                .fill(BLUE)
                        ).clicked() { *action = Some(Action::Lock); }
                    });
                });
            });
    }
    fn section_title(ui: &mut egui::Ui, title: &str) {
        typography::title_label(ui, title, INK);
    }
    fn form_label(ui: &mut egui::Ui, title: &str) {
        ui.label(RichText::new(title).size(21.0).color(INK));
    }

    fn setup_wizard(&mut self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        let available = ui.available_width();
        let max_width = available.min(850.0);
        ui.add_space(18.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(format!("SETUP  •  STEP {} OF 4", (self.wizard_step + 1).min(4)))
                .size(18.0).strong().color(MUTED));
            ui.add_space(8.0);
        });
        ui.horizontal(|ui| {
            ui.add_space(((available - max_width)/2.0).max(0.0));
            ui.vertical(|ui| {
                ui.set_width(max_width);
                egui::Frame::new().fill(PANEL).stroke(Stroke::new(1.0,BORDER))
                    .corner_radius(egui::CornerRadius::same(18))
                    .inner_margin(egui::Margin::same(28)).show(ui, |ui| {
                        let wide = ui.available_width();
                        match self.wizard_step {
                            0 => {
                                typography::heading(ui,"WELCOME TO NEXYRA PASSW");
                                ui.add_space(12.0);
                                ui.label("Create a private space for your website passwords. Setup takes just a few steps.");
                                ui.add_space(15.0);
                                ui.label("• Choose a master password");
                                ui.label("• Save a separate recovery backup");
                                ui.label("• Protect this device when supported");
                                ui.add_space(20.0);
                                if ui.add_sized([wide,64.0],egui::Button::new(RichText::new("GET STARTED").strong().color(Color32::WHITE)).fill(BLUE)).clicked() {
                                    *action=Some(Action::WizardNext);
                                }
                            }
                            1 => {
                                typography::heading(ui,"CREATE YOUR MASTER PASSWORD");
                                ui.label("You'll use this password to open Nexyra Passw. Make it memorable and hard to guess.");
                                ui.add_space(14.0);
                                Self::form_label(ui,"Master password");
                                ui.add_sized([wide,58.0],egui::TextEdit::singleline(&mut self.master).password(true).hint_text("At least 14 characters"));
                                Self::form_label(ui,"Confirm master password");
                                ui.add_sized([wide,58.0],egui::TextEdit::singleline(&mut self.master_again).password(true).hint_text("Enter it again"));
                                ui.add_space(16.0);
                                ui.horizontal(|ui| {
                                    if ui.button("BACK").clicked(){*action=Some(Action::WizardBack);}
                                    if ui.add_enabled(self.master.chars().count() >= 14 && self.master == self.master_again,
                                        egui::Button::new("CONTINUE").fill(BLUE)).clicked(){*action=Some(Action::WizardNext);}
                                });
                            }
                            2 => {
                                typography::heading(ui,"SAVE YOUR RECOVERY BACKUP");
                                ui.label("This backup lets you regain access if you change computers or lose device protection.");
                                ui.add_space(8.0);
                                ui.label(RichText::new("Save it to a USB drive or another separate, secure location. Don't keep your only copy beside the vault.").color(MUTED));
                                ui.add_space(12.0);
                                if ui.add_sized([wide,60.0],egui::Button::new(
                                    if self.wizard_backup_path.is_some() {"CHANGE BACKUP LOCATION"} else {"CHOOSE WHERE TO SAVE BACKUP"}
                                )).clicked(){*action=Some(Action::WizardChooseBackup);}
                                ui.label(if self.wizard_backup_path.is_some(){"✓ Backup destination selected"}else{"No backup destination selected yet"});
                                ui.checkbox(&mut self.recovery_backup_confirmed,"I'll keep this recovery backup somewhere separate and safe");
                                ui.add_space(12.0);
                                ui.horizontal(|ui| {
                                    if ui.button("BACK").clicked(){*action=Some(Action::WizardBack);}
                                    if ui.add_enabled(self.wizard_backup_path.is_some() && self.recovery_backup_confirmed,
                                        egui::Button::new("CONTINUE").fill(BLUE)).clicked(){*action=Some(Action::WizardNext);}
                                });
                            }
                            _ => {
                                typography::heading(ui,"PROTECT THIS DEVICE");
                                let h = self.hardware_status.clone().unwrap_or_else(|| hardware::status(&self.db()));
                                if h.provider_reachable {
                                    ui.label("This computer supports device protection. Nexyra can use it together with your master password.");
                                    ui.checkbox(&mut self.wizard_enable_device,"Enable device protection (recommended)");
                                    ui.label(RichText::new("Your computer may ask for a device-authentication or permissions check.").color(MUTED));
                                } else {
                                    self.wizard_enable_device = false;
                                    ui.label(h.guidance);
                                    #[cfg(target_os="linux")]
                                    if h.issue == Some(hardware::HardwareIssue::PermissionDenied) {
                                        if ui.add_sized([wide, 58.0], egui::Button::new("ENABLE DEVICE ACCESS…").fill(BLUE)).clicked() {
                                            *action = Some(Action::RequestDeviceAccess);
                                        }
                                        ui.label("Your computer may ask you to sign in through its own authorization dialog. After approval, complete setup and sign out/back in before turning on device protection.");
                                    }
                                    if ui.button("CHECK AGAIN").clicked(){*action=Some(Action::RefreshHardware);}
                                    ui.label(RichText::new("You can finish now and enable device protection later in Settings.").color(MUTED));
                                }
                                ui.add_space(14.0);
                                ui.horizontal(|ui| {
                                    if ui.button("BACK").clicked(){*action=Some(Action::WizardBack);}
                                    if ui.add_sized([wide.min(360.0),64.0],egui::Button::new("FINISH SETUP").fill(BLUE)).clicked(){*action=Some(Action::Create);}
                                });
                            }
                        }
                    });
            });
        });
    }
    fn locked_ui(&mut self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        if !initialized(&self.db()) {
            self.setup_wizard(ui, action);
            return;
        }
        let width = ui.available_width();
        let form_width = width.min(800.0);
        ui.add_space(24.0);
        ui.horizontal(|ui| {
            ui.add_space(((width-form_width)/2.0).max(0.0));
            ui.vertical(|ui| {
                ui.set_width(form_width);
                typography::heading(ui,"UNLOCK YOUR VAULT");
                ui.add_space(12.0);
                egui::Frame::new().fill(PANEL).stroke(Stroke::new(1.0,BORDER))
                    .corner_radius(egui::CornerRadius::same(18))
                    .inner_margin(egui::Margin::same(28)).show(ui,|ui|{
                        let w = ui.available_width();
                        Self::form_label(ui,"Master password");
                        ui.add_sized([w,58.0],egui::TextEdit::singleline(&mut self.master)
                            .password(true).hint_text("Enter your master password"));
                        ui.add_space(8.0);
                        if self.use_hardware {
                            let h = self.hardware_status.clone().unwrap_or_else(|| hardware::status(&self.db()));
                            if h.provider_reachable { ui.label("✓ Device protection is enabled"); }
                            else { ui.label("Device protection needs attention. You can still open your vault with your recovery backup."); }
                            if ui.button("USE RECOVERY KEY INSTEAD").clicked(){*action=Some(Action::PickRecovery);}
                        } else {
                            if ui.button(if self.factor.is_empty(){"CHOOSE RECOVERY KEY"}else{"✓ RECOVERY KEY SELECTED — CHANGE"}).clicked(){
                                *action=Some(Action::PickRecovery);
                            }
                        }
                        ui.add_space(16.0);
                        if ui.add_sized([w,64.0],egui::Button::new(RichText::new("UNLOCK").strong().color(Color32::WHITE)).fill(BLUE)).clicked(){
                            *action=Some(Action::Unlock);
                        }
                    });
            });
        });
    }

    fn vault_ui(&mut self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        ui.horizontal_wrapped(|ui| {
            for (id,label) in [(0,"MY PASSWORDS"),(1,"ADD PASSWORD"),(2,"SETTINGS")] {
                if ui.selectable_label(self.tab==id,label).clicked() {self.tab=id;}
            }
        });
        ui.add_space(8.0);
        match self.tab {
            0 => self.list_ui(ui, action),
            1 => self.generator_ui(ui, action),
            _ => self.security_ui(ui, action),
        }
    }

    fn list_ui(&mut self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        typography::heading(ui, "Saved passwords");
        if ui.button("+ ADD PASSWORD").clicked(){self.tab=1;}
        ui.add_space(8.0);
        let entries = self.session.as_ref().map(Session::list).unwrap_or_default();
        if entries.is_empty() {ui.label("No saved passwords yet. Select ADD PASSWORD to get started.");}
        egui::ScrollArea::vertical().id_salt("vault_rows").auto_shrink([false, false]).show(ui,|ui|{
            for entry in entries {
                let url = entry.url;
                egui::Frame::group(ui.style()).fill(PANEL)
                    .corner_radius(egui::CornerRadius::same(10)).show(ui,|ui|{
                        ui.horizontal_wrapped(|ui|{
                            ui.vertical(|ui|{
                                ui.label(RichText::new(&url).strong().color(INK));
                                ui.label(RichText::new("••••••••••••••••••••••••").color(MUTED));
                            });
                            if ui.button("Copy").clicked(){*action=Some(Action::Copy(url.clone(),false));}
                            if ui.button("Rotate").clicked(){*action=Some(Action::Rotate(url.clone()));}
                            if ui.button("Delete").clicked(){self.delete_target=Some(url.clone());self.delete_phrase.clear();}
                        });
                        if entry.pending {
                            ui.separator();
                            ui.label(RichText::new("NEW PASSWORD READY — change it on the website, then confirm it works.").color(PINK));
                            ui.horizontal_wrapped(|ui|{
                                if ui.button("Copy pending password").clicked(){*action=Some(Action::Copy(url.clone(),true));}
                                if ui.button("Discard candidate").clicked(){*action=Some(Action::Discard(url.clone()));}
                            });
                            let mut verified = self.verified_site_change
                                && self.verified_site_target.as_deref() == Some(url.as_str());
                            if ui.checkbox(&mut verified,"I changed the password on this website and confirmed I can sign in").changed() {
                                self.verified_site_change = verified;
                                self.verified_site_target = if verified {Some(url.clone())} else {None};
                            }
                            if ui.add_enabled(verified, egui::Button::new("Confirm rotation")).clicked(){
                                *action=Some(Action::Commit(url.clone()));
                            }
                        }
                        if self.delete_target.as_deref()==Some(url.as_str()) {
                            ui.separator();
                            ui.label(RichText::new("Delete permanently from live vault? Encrypted backups may retain the old password.").color(DANGER));
                            ui.horizontal(|ui|{
                                ui.add(egui::TextEdit::singleline(&mut self.delete_phrase).hint_text("Type DELETE"));
                                if ui.button("Confirm delete").clicked(){*action=Some(Action::Delete(url.clone()));}
                                if ui.button("Cancel").clicked(){self.delete_target=None;self.delete_phrase.clear();}
                            });
                        }
                    });
                ui.add_space(6.0);
            }
        });
    }
    fn generator_ui(&mut self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        typography::heading(ui, "ADD A PASSWORD");
        egui::Frame::new().fill(PANEL).stroke(Stroke::new(1.0,BORDER))
            .inner_margin(egui::Margin::same(24)).corner_radius(egui::CornerRadius::same(14))
            .show(ui,|ui|{
                Self::form_label(ui,"Website or name");
                ui.add_sized([ui.available_width().min(780.0), 58.0],
                    egui::TextEdit::singleline(&mut self.url).hint_text("github.com"));
                ui.add_space(10.0);
                if ui.add_sized([ui.available_width().min(780.0),62.0],
                    egui::Button::new("GENERATE, SAVE & COPY").fill(BLUE)).clicked(){*action=Some(Action::Generate);}
                ui.add_space(14.0);
                ui.collapsing("ADVANCED PASSWORD OPTIONS", |ui| {
                    ui.checkbox(&mut self.newline,"Include a line break (many websites reject this)");
                    ui.checkbox(&mut self.use_manual_candidate,"Type a replacement password instead of generating one");
                    if self.use_manual_candidate {
                        ui.add_sized([ui.available_width().min(780.0),58.0],
                            egui::TextEdit::singleline(&mut self.manual_candidate).password(true).hint_text("Replacement password"));
                    }
                    ui.label("To replace a saved password, choose ROTATE beside that website in MY PASSWORDS.");
                });
            });
    }
    fn security_ui(&mut self, ui: &mut egui::Ui, action: &mut Option<Action>) {
        typography::heading(ui, "SECURITY & RECOVERY");
        let h = self.hardware_status.clone().unwrap_or_else(|| hardware::status(&self.db()));
        egui::Frame::new().fill(PANEL).stroke(Stroke::new(1.0,BORDER))
            .inner_margin(egui::Margin::same(24)).corner_radius(egui::CornerRadius::same(14))
            .show(ui,|ui|{
                Self::section_title(ui,"DEVICE PROTECTION");
                let description = if h.enrolled {"ON — This device is enrolled"}
                    else if h.provider_reachable {"AVAILABLE — You can turn it on"}
                    else {"UNAVAILABLE — You can still use your recovery backup"};
                ui.label(description);
                if !h.provider_reachable { ui.label(h.guidance); }
                ui.label("Your master password is always required. Device protection is optional.");
                #[cfg(target_os="linux")]
                if h.issue == Some(hardware::HardwareIssue::PermissionDenied) {
                    if ui.button("ENABLE DEVICE ACCESS…").clicked(){ *action = Some(Action::RequestDeviceAccess); }
                    ui.label("Your computer handles the login prompt. Sign out and back in after approval.");
                }
                if ui.button("CHECK DEVICE AGAIN").clicked(){*action=Some(Action::RefreshHardware);}
                if !h.enrolled && h.provider_reachable {
                    ui.add_space(12.0);
                    ui.label("Keep a separate recovery backup before enrolling this device.");
                    ui.add(egui::TextEdit::singleline(&mut self.old_master).password(true).hint_text("Confirm master password"));
                    if self.factor.is_empty() && ui.button("CHOOSE RECOVERY BACKUP").clicked(){*action=Some(Action::PickRecovery);}
                    ui.checkbox(&mut self.recovery_backup_confirmed,"I've safely backed up and tested my recovery key");
                    if ui.add_enabled(!self.factor.is_empty() && self.recovery_backup_confirmed,
                        egui::Button::new("ENABLE DEVICE PROTECTION").fill(BLUE)).clicked(){*action=Some(Action::HardwareEnroll);}
                }
                if h.enrolled {
                    ui.add_space(8.0);
                    ui.checkbox(&mut self.revoke_confirmed,"I verified my recovery backup works");
                    if ui.add_enabled(self.revoke_confirmed, egui::Button::new("REMOVE DEVICE PROTECTION")).clicked(){
                        *action=Some(Action::HardwareRevoke);
                    }
                }
                ui.separator();
                ui.label("The vault locks automatically after 20 minutes without activity.");
            });
        ui.add_space(10.0);
        ui.collapsing("CHANGE MASTER PASSWORD",|ui|{
            ui.add(egui::TextEdit::singleline(&mut self.old_master).password(true).hint_text("Current master password"));
            ui.add(egui::TextEdit::singleline(&mut self.new_master).password(true).hint_text("New master password"));
            ui.add(egui::TextEdit::singleline(&mut self.new_master_again).password(true).hint_text("Confirm new password"));
            if ui.button("SAVE NEW MASTER PASSWORD").clicked(){*action=Some(Action::ChangeMaster);}
        });
        ui.collapsing("REPLACE RECOVERY BACKUP",|ui|{
            ui.label("Save a fresh recovery backup in another secure location. Keep older backups until you have verified this one works.");
            ui.add(egui::TextEdit::singleline(&mut self.old_master).password(true).hint_text("Current master password"));
            if self.factor.is_empty() && ui.button("CHOOSE CURRENT RECOVERY KEY").clicked(){*action=Some(Action::PickRecovery);}
            if ui.button(if self.new_factor.is_empty(){"CHOOSE NEW BACKUP LOCATION"}else{"✓ NEW BACKUP LOCATION SELECTED — CHANGE"}).clicked(){
                *action=Some(Action::PickNewRecovery);
            }
            if ui.add_enabled(!self.factor.is_empty() && !self.new_factor.is_empty(),egui::Button::new("SAVE NEW RECOVERY KEY")).clicked(){
                *action=Some(Action::ChangeFactor);
            }
        });
    }

}

impl Drop for NexyraApp {
    fn drop(&mut self) { self.clear_auth_input(); self.url.zeroize(); self.manual_candidate.zeroize(); }
}

impl eframe::App for NexyraApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // egui 0.37 may call logic while the viewport is hidden; keep the
        // inactivity timeout enforced even when the app is minimized.
        if self.session.is_some() && self.last_activity.elapsed() >= LOCK_AFTER {
            self.lock();
            self.notice = "Locked after 20 minutes of inactivity.".into();
        }
        self.expire_clipboard();
        ctx.request_repaint_after(Duration::from_secs(1));
    }
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Lock unattended vaults and expire *only our* clipboard content.
        if ui.input(|i| i.events.iter().any(|e| matches!(e,
            egui::Event::PointerMoved(_) | egui::Event::PointerButton{..} |
            egui::Event::Key{..} | egui::Event::Text(_) | egui::Event::Paste(_)))) {
            self.last_activity=Instant::now();
        }
        self.expire_clipboard();
        if self.session.is_some() && self.last_activity.elapsed()>=LOCK_AFTER {
            self.lock();self.notice="Locked after 20 minutes of inactivity.".into();
        }
        ui.ctx().request_repaint_after(Duration::from_secs(1));
        let mut action = None;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(LIGHT).inner_margin(egui::Margin::same(18)))
            .show(ui,|ui|{
                self.header(ui,&mut action);
                ui.add_space(12.0);
                if !self.notice.is_empty(){
                    ui.label(RichText::new(&self.notice).size(19.0).color(SUCCESS));
                }
                if !self.error.is_empty(){
                    ui.label(RichText::new(format!("Operation failed: {}",self.error)).size(20.0).strong().color(DANGER));
                }
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui,|ui|{
                    if self.session.is_some(){self.vault_ui(ui,&mut action);}
                    else{self.locked_ui(ui,&mut action);}
                    ui.add_space(18.0);
                });
            });
        if let Some(a)=action {self.process(a);}
    }
}

fn main()->Result<(),Box<dyn std::error::Error>> {
    #[cfg(unix)] if unsafe {libc::geteuid()}==0 {return Err("Never run a password vault using sudo/root".into());}
    // The app's embedded, branded N + PASSW icon is independent of the OS
    // installer and does not load assets or fonts from the network.
    let app_icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))?;
    let options=eframe::NativeOptions {
        viewport:egui::ViewportBuilder::default().with_inner_size([1180.0,800.0])
            .with_min_inner_size([800.0,620.0]).with_app_id("nexyra-passw").with_icon(app_icon),
        ..Default::default()
    };
    eframe::run_native("NEXYRA PASSW GENERATOR",options,Box::new(|context|{
        context.egui_ctx.set_visuals(egui::Visuals::dark());
        // Font data is embedded into the executable at build time — offline at runtime.
        // Headings use original licensed Nexyra font when supplied; Montserrat fallback otherwise.
        typography::install(&context.egui_ctx);
        let pixels = include_bytes!("../assets/nexyra-wordmark.rgba");
        let wordmark = egui::ColorImage::from_rgba_unmultiplied([816, 170], pixels);
        let texture = context.egui_ctx.load_texture("nexyra-original-vector-wordmark", wordmark, egui::TextureOptions::LINEAR);
        let mut app = NexyraApp::default();
        app.brand_wordmark = Some(texture);
        Ok(Box::new(app))
    }))?;
    Ok(())
}

#[cfg(test)]
mod guided_setup_tests {
    use super::*;
    #[test]
    fn inactivity_timeout_is_twenty_minutes() {
        assert_eq!(LOCK_AFTER.as_secs(), 1200);
    }
    #[test]
    fn no_plaintext_recovery_path_is_required_for_new_users() {
        let app = NexyraApp::default();
        assert_eq!(app.wizard_step, 0);
        assert!(app.wizard_backup_path.is_none());
    }
}

//! One dedicated, non-synchronizing generic-password item. Only an explicit connection test or consented voice session reads the secret. No
//! startup probes, command line arguments, network requests or raw errors.
use super::*;
use security_framework::{
    item::{ItemAddOptions, ItemAddValue, ItemClass, ItemSearchOptions},
    passwords::{PasswordOptions, delete_generic_password_options},
};
use std::thread::JoinHandle;
use zeroize::Zeroizing;

pub const GEMINI: isize = 62;
pub const SAVE: isize = 80;
pub const CHECK: isize = 81;
pub const DELETE: isize = 82;
pub const CONFIRM: isize = 83;
pub const CANCEL: isize = 89;
pub const FIELD: isize = 140;
const SERVICE_ID: &str = "com.ayhangurbangeldiyev.openrustdive.alphavoice.gemini-live";
const ACCOUNT: &str = "personal-api-key";

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    #[default]
    Unchecked,
    Busy,
    Present,
    Empty,
    ConfirmDelete,
    Exists,
    Failed,
    Invalid,
    Deleted,
}
impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unchecked => "Kayıtlı anahtar varsa önce Anahtar Zinciri’ni kontrol et.",
            Self::Busy => "Anahtar Zinciri bekleniyor…",
            Self::Present => "✓ Anahtar kayıtlı. Şimdi bağlantıyı test edebilirsin.",
            Self::Empty => "Kayıt bulunamadı. Anahtarı yapıştır ve kaydet.",
            Self::ConfirmDelete => "Yerel kopya silinsin mi? Google anahtarı etkin kalır.",
            Self::Exists => "Kayıt zaten var. “Kaydı kontrol et” ile devam et.",
            Self::Failed => "Kayıt doğrulanamadı. Anahtar Zinciri erişimini kontrol et.",
            Self::Invalid => "Geçersiz biçim. Yalnızca API anahtarını yapıştır.",
            Self::Deleted => "Yerel kayıt silindi. Google anahtarı etkin kalır.",
        }
    }
}
enum Request {
    Save(Zeroizing<String>),
    Check,
    Delete,
}
fn valid(s: &str) -> bool {
    (16..=512).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
}
fn perform(req: Request) -> Status {
    perform_for(SERVICE_ID, req)
}
fn perform_for(service: &str, req: Request) -> Status {
    let mut options = PasswordOptions::new_generic_password(service, ACCOUNT);
    options.set_access_synchronized(Some(false));
    let result = match req {
        Request::Save(secret) => {
            // SecItemAdd only. Never update an existing item (even across two app instances).
            // No kSecAttrSynchronizable flag, so macOS creates a local item.
            let mut item = ItemAddOptions::new(ItemAddValue::Data {
                class: ItemClass::generic_password(),
                data: core_foundation::data::CFData::from_buffer(secret.as_bytes()),
            });
            return match item.set_service(service).set_account_name(ACCOUNT).add() {
                Ok(()) if perform_for(service, Request::Check) == Status::Present => {
                    Status::Present
                }
                Err(e) if e.code() == -25299 => Status::Exists,
                _ => Status::Failed,
            };
        }
        Request::Delete => delete_generic_password_options(options).map(|_| Status::Deleted),
        Request::Check => ItemSearchOptions::new()
            .class(ItemClass::generic_password())
            .service(service)
            .account(ACCOUNT)
            .cloud_sync(Some(false))
            .load_attributes(true)
            .limit(1)
            .search()
            .map(|items| {
                if items.is_empty() {
                    Status::Empty
                } else {
                    Status::Present
                }
            }),
    };
    match result {
        Ok(status) => status,
        Err(e) if e.code() == -25300 => Status::Empty,
        Err(_) => Status::Failed,
    }
}

#[derive(Default)]
pub struct Vault {
    pub state: Cell<Status>,
    task: RefCell<Option<JoinHandle<Status>>>,
}
fn key_field(ui: &Ui) -> Option<Retained<NSSecureTextField>> {
    ui.window.contentView()?.viewWithTag(FIELD)?.downcast().ok()
}

impl Controller {
    pub fn clear_key(&self) {
        let ui = self.ui();
        if ui.page.get() == GEMINI {
            if let Some(field) = key_field(ui) {
                ui.window.makeFirstResponder(None);
                field.setStringValue(&s(""));
            }
            if ui.vault.state.get() == Status::ConfirmDelete {
                ui.vault.state.set(Status::Present);
            }
        }
    }
    pub fn key_action(&self, tag: isize) {
        let ui = self.ui();
        let vault = &ui.vault;
        if ui.page.get() != GEMINI
            || !ui.window.isVisible()
            || ui.test_mode
            || vault.task.borrow().is_some()
        {
            return;
        }
        let req = match tag {
            SAVE => {
                let Some(field) = key_field(ui) else { return };
                if vault.state.get() == Status::Present {
                    return;
                }
                if !ui.window.makeFirstResponder(None) {
                    vault.state.set(Status::Invalid);
                    self.show_page(GEMINI);
                    return;
                }
                let raw = Zeroizing::new(field.stringValue().to_string());
                let token = Zeroizing::new(raw.trim().to_owned());
                self.clear_key();
                if !valid(&token) {
                    vault.state.set(Status::Invalid);
                    self.show_page(GEMINI);
                    return;
                }
                Request::Save(token)
            }
            CANCEL if vault.state.get() == Status::ConfirmDelete => {
                vault.state.set(Status::Present);
                self.show_page(GEMINI);
                return;
            }
            CHECK => Request::Check,
            DELETE if vault.state.get() == Status::Present => {
                self.clear_key();
                vault.state.set(Status::ConfirmDelete);
                self.show_page(GEMINI);
                return;
            }
            CONFIRM if vault.state.get() == Status::ConfirmDelete => Request::Delete,
            _ => return,
        };
        self.clear_key();
        vault.state.set(Status::Busy);
        match std::thread::Builder::new()
            .name("gemini-keychain".into())
            .spawn(move || perform(req))
        {
            Ok(task) => {
                vault.task.replace(Some(task));
                self.poll_key();
            }
            Err(_) => vault.state.set(Status::Failed),
        }
        self.show_page(GEMINI);
    }

    pub fn poll_key(&self) {
        let ui = self.ui();
        let Some(task) = ui.vault.task.take() else {
            return;
        };
        if !task.is_finished() {
            ui.vault.task.replace(Some(task));
            // SAFETY: pollKey: is a one-argument main-loop selector on the
            // retained controller. Only one pending request can schedule it.
            unsafe { self.performSelector_withObject_afterDelay(sel!(pollKey:), None, 0.1) }
            return;
        }
        ui.vault.state.set(task.join().unwrap_or(Status::Failed));
        if ui.window.isVisible() && matches!(ui.page.get(), GEMINI | ACCOUNTS) {
            self.show_page(ui.page.get());
        }
    }
}
pub fn read_voice_key() -> Result<Zeroizing<Vec<u8>>, &'static str> {
    let mut opts = PasswordOptions::new_generic_password(SERVICE_ID, ACCOUNT);
    opts.set_access_synchronized(Some(false));
    let key = Zeroizing::new(
        security_framework::passwords::generic_password(opts)
            .map_err(|_| "Önce Gemini ayarlarında bir anahtar kaydet.")?,
    );
    if !std::str::from_utf8(&key).is_ok_and(valid) {
        return Err("Anahtar biçimi geçersiz.");
    }
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Creates and removes one unique synthetic macOS Keychain item"]
    fn isolated_keychain_roundtrip() {
        let service = format!(
            "org.openrustdive.synthetic.{}.{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let fake = Zeroizing::new(format!("AQ.{}", "synthetic-only_".repeat(4)));
        assert!(valid(&fake));
        assert_eq!(perform_for(&service, Request::Check), Status::Empty);
        let saved = perform_for(&service, Request::Save(fake.clone()));
        let second = perform_for(
            &service,
            Request::Save(Zeroizing::new("different-synthetic-key".to_string())),
        );
        let mut opts = PasswordOptions::new_generic_password(&service, ACCOUNT);
        opts.set_access_synchronized(Some(false));
        let matches = security_framework::passwords::generic_password(opts)
            .is_ok_and(|v| v == fake.as_bytes());
        let deleted = perform_for(&service, Request::Delete);
        assert_eq!(saved, Status::Present);
        assert_eq!(second, Status::Exists);
        assert!(matches);
        assert_eq!(deleted, Status::Deleted);
        assert_eq!(perform_for(&service, Request::Check), Status::Empty);
    }
    #[test]
    fn local_shape_is_not_authentication() {
        for invalid in [
            "",
            " ",
            "foo bar baz foo bar",
            "line1-all-characters\nmore",
            "https://invalid.test/?key=",
        ] {
            assert!(!valid(invalid))
        }
        assert!(valid("synthetic_token-for-ui-only"));
        assert!(!valid(&"x".repeat(513)));
        assert!(Status::Present.label().contains("kayıtlı"));
    }
}

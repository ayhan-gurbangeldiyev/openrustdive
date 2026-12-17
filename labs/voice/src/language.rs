use objc2_foundation::{NSLocale, NSUserDefaults};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
pub const SYSTEM: isize = 96;
pub const TURKISH: isize = 98;
const KEY: &str = "VoiceLanguage";
static TR: AtomicBool = AtomicBool::new(false);
static CHOICE: AtomicUsize = AtomicUsize::new(0);
fn resolve(choice: usize, first: &str) -> bool {
    match choice {
        1 => false,
        2 => true,
        _ => first
            .split(['-', '_'])
            .next()
            .is_some_and(|s| s.eq_ignore_ascii_case("tr")),
    }
}
pub fn load() {
    let n = NSUserDefaults::standardUserDefaults().integerForKey(&super::s(KEY));
    let choice = if (0..=2).contains(&n) { n as usize } else { 0 };
    let lang = NSLocale::preferredLanguages()
        .firstObject()
        .map(|v| v.to_string())
        .unwrap_or_default();
    select(choice, &lang);
}
fn select(choice: usize, first: &str) {
    CHOICE.store(choice, Ordering::Relaxed);
    TR.store(resolve(choice, first), Ordering::Relaxed);
}
pub fn choose(tag: isize) {
    let n = tag - SYSTEM;
    NSUserDefaults::standardUserDefaults().setInteger_forKey(n, &super::s(KEY));
    load();
}
pub fn choice() -> usize {
    CHOICE.load(Ordering::Relaxed)
}
pub fn preview_tr() {
    select(2, "tr");
}
pub fn turkish() -> bool {
    TR.load(Ordering::Relaxed)
}
const STRINGS: &[(&str, &str)] = &[
    (
        "Voice chat   ·   Apple Silicon",
        "Türkçe sesli sohbet   ·   Apple Silicon",
    ),
    ("Voice chat", "Türkçe sesli sohbet"),
    ("Google AI Studio key", "Google AI Studio anahtarı"),
    ("Get a key ↗", "Anahtar al ↗"),
    ("••••••••   Key hidden", "••••••••   Anahtar gizli"),
    (
        "Paste your Gemini API key",
        "Gemini API anahtarını buraya yapıştır",
    ),
    ("Gemini API key", "Gemini API anahtarı"),
    (
        "Check Keychain first if you already saved a key.",
        "Kayıtlı anahtar varsa önce Anahtar Zinciri’ni kontrol et.",
    ),
    (
        "The field clears after saving. Clear your clipboard too.",
        "Alan kayıttan sonra temizlenir. Anahtarı panodan da temizle.",
    ),
    (
        "Voice chat → Test connection. Microphone stays off.",
        "Türkçe sohbet → Bağlantıyı test et. Mikrofon kapalı kalır.",
    ),
    ("Usage", "Kullanım"),
    ("Check Keychain", "Kaydı kontrol et"),
    ("Save key", "Anahtarı kaydet"),
    ("Cancel", "Vazgeç"),
    ("Remove from Mac", "Bu Mac’ten sil"),
    ("Remove…", "Kaydı sil…"),
    ("Waiting…", "Bekleniyor…"),
    ("Voice chat →", "Türkçe sohbet →"),
    ("Agent mode →", "Ajan modu →"),
    ("Could not open agent mode.", "Ajan modu açılamadı."),
    ("Waiting for Keychain…", "Anahtar Zinciri bekleniyor…"),
    (
        "✓ Key saved. You can now test your connection.",
        "✓ Anahtar kayıtlı. Şimdi bağlantıyı test edebilirsin.",
    ),
    (
        "No key found. Paste a key and save it.",
        "Kayıt bulunamadı. Anahtarı yapıştır ve kaydet.",
    ),
    (
        "Remove local copy? The key stays active at Google.",
        "Yerel kopya silinsin mi? Google anahtarı etkin kalır.",
    ),
    (
        "Key already exists. Choose Check Keychain.",
        "Kayıt zaten var. “Kaydı kontrol et” ile devam et.",
    ),
    (
        "Could not verify. Check Keychain access.",
        "Kayıt doğrulanamadı. Anahtar Zinciri erişimini kontrol et.",
    ),
    (
        "Invalid format. Paste only the API key.",
        "Geçersiz biçim. Yalnızca API anahtarını yapıştır.",
    ),
    (
        "Removed locally. Key still active at Google.",
        "Yerel kayıt silindi. Google anahtarı etkin kalır.",
    ),
    (
        "Save a key in Gemini settings first.",
        "Önce Gemini ayarlarında bir anahtar kaydet.",
    ),
    ("Invalid key format.", "Anahtar biçimi geçersiz."),
    ("Reach the star", "Yıldıza ulaş"),
    ("Back to chat", "Sohbete dön"),
    ("Voice game", "Sesli oyun"),
    (
        "Speech transcription   ·   5 minutes",
        "Ses metne çevrilir   ·   5 dakika",
    ),
    (
        "Spoken replies   ·   Up to 5 minutes",
        "Sesli yanıt   ·   En fazla 5 dakika",
    ),
    (
        "Start whenever you’re ready.",
        "Hazır olduğunda oturumu başlat.",
    ),
    (
        "Say “right”, “left” or “reset”. Only this game changes.",
        "“Sağ”, “sol” veya “başa” de. Yalnızca oyun değişir.",
    ),
    (
        "Use headphones. Closing this window ends the session.",
        "Kulaklık önerilir. Pencereyi kapatmak oturumu durdurur.",
    ),
    (
        "While active, all microphone audio including ambient sound goes to Google.",
        "Açıkken ortam sesi dahil tüm mikrofon sesi Google’a gönderilir.",
    ),
    (
        "Charges may apply. On the free tier, content may be used for product",
        "Ücret uygulanabilir. Ücretsiz katmanda içerik ürün geliştirmede",
    ),
    (
        "improvement. Use a free project and sample data for testing.",
        "kullanılabilir. Bu deneme için ücretsiz proje ve örnek veri kullan.",
    ),
    (
        "Testing connects to Google without opening the microphone.",
        "Bağlantı testi Google’a bağlanır. Mikrofonu açmaz.",
    ),
    ("Stop session", "Oturumu durdur"),
    ("Test connection", "Bağlantıyı test et"),
    ("Allow and start microphone", "Onayla ve mikrofonu aç"),
    ("Stopping…", "Durduruluyor…"),
    (
        "Bring the window forward and confirm again.",
        "Pencereyi öne al ve mikrofonu tekrar onayla.",
    ),
    (
        "Testing Google connection. Microphone off.",
        "Google bağlantısı deneniyor. Mikrofon kapalı.",
    ),
    (
        "Checking permission and connection…",
        "İzin ve bağlantı kontrol ediliyor…",
    ),
    (
        "✓ Connected to Gemini Live. Microphone off.",
        "✓ Gemini Live bağlantısı kuruldu. Mikrofon kapalı.",
    ),
    (
        "Session stopped. Microphone off.",
        "Oturum durdu. Mikrofon kapalı.",
    ),
    (
        "Audio stopped unexpectedly.",
        "Ses işlemi beklenmedik şekilde durdu.",
    ),
    (
        "●  Mic on   ·   Gemini speaking",
        "●  Mikrofon açık   ·   Gemini yanıtlıyor",
    ),
    (
        "●  Mic on   ·   Listening",
        "●  Mikrofon açık   ·   Dinliyorum",
    ),
    ("Microphone not found.", "Mikrofon bulunamadı."),
    ("Audio output not found.", "Ses çıkışı bulunamadı."),
    ("Unable to open microphone.", "Mikrofon açılamadı."),
    ("Unable to open audio output.", "Ses çıkışı açılamadı."),
    ("Unable to start microphone.", "Mikrofon başlatılamadı."),
    ("Unable to start output.", "Ses çıkışı başlatılamadı."),
    ("Unable to open speaker.", "Hoparlör açılamadı."),
    (
        "Select the Mac’s built-in audio devices.",
        "Mac’in yerleşik ses aygıtlarını seçin.",
    ),
    (
        "Connection closed. Session ended.",
        "Bağlantı kapandı. Oturum sona erdi.",
    ),
    (
        "Unexpected Gemini response. Session stopped.",
        "Beklenmeyen Gemini yanıtı. Oturum durdu.",
    ),
    (
        "Voice session failed to start.",
        "Ses oturumu başlatılamadı.",
    ),
    ("Session failed to start.", "Oturum başlatılamadı."),
    (
        "Five minutes elapsed. Session ended.",
        "5 dakika doldu. Oturum kapandı.",
    ),
    ("Microphone unavailable.", "Mikrofon desteği bulunamadı."),
    ("Audio input unavailable.", "Ses girişi bulunamadı."),
    ("Microphone access denied.", "Mikrofon izni verilmedi."),
    (
        "System Settings → Privacy & Security → Microphone",
        "Sistem Ayarları → Gizlilik ve Güvenlik → Mikrofon",
    ),
    (
        "Playback queue full. Session stopped.",
        "Ses kuyruğu doldu. Oturum durdu.",
    ),
    (
        "Could not connect to Google.",
        "Google bağlantısı kurulamadı.",
    ),
    (
        "Google rejected the key. Check AI Studio.",
        "Google anahtarı reddetti. AI Studio’da kontrol et.",
    ),
    (
        "Check your project’s Gemini Live access.",
        "Projenin Gemini Live erişimini kontrol et.",
    ),
    (
        "Google quota reached. Check usage.",
        "Google kota sınırı. Kullanımı kontrol et.",
    ),
    (
        "Google declined the connection.",
        "Google bağlantıyı kabul etmedi.",
    ),
    (
        "Secure connection failed. Check network.",
        "Güvenli bağlantı kurulamadı. Ağı kontrol et.",
    ),
    (
        "Check your key, quota and Gemini Live access.",
        "Gemini Live kurulamadı. Anahtar, kota veya model erişimini kontrol et.",
    ),
    ("Connection timed out.", "Bağlantı zaman aşımına uğradı."),
    ("Microphone off.", "Mikrofon kapalı."),
    (
        "Audio or permission disconnected.",
        "Mikrofon izni veya ses bağlantısı kesildi.",
    ),
    (
        "Audio stopped. Check permissions and device.",
        "Ses akışı durdu. Mikrofon iznini ve ses aygıtını kontrol et.",
    ),
    (
        "Audio upload timed out.",
        "Ses gönderimi zaman aşımına uğradı.",
    ),
    ("‹  Accounts", "‹  Hesaplar"),
    ("Accounts & Sign-In", "Hesaplar ve giriş"),
    ("Accounts & Sign-In…", "Hesaplar ve giriş…"),
    ("Usage & Costs", "Kullanım ve maliyet"),
    ("Usage & Costs…", "Kullanım ve maliyet…"),
    ("Settings…", "Ayarlar…"),
    ("Settings", "Ayarlar"),
    ("Stop Voice", "Sesi durdur"),
    ("Show or Hide Assistant", "Asistanı göster veya gizle"),
    ("Play or Pause Sample", "Örneği oynat veya duraklat"),
    ("Stop Playback", "Oynatmayı durdur"),
    ("Report an Issue…", "Sorun bildir…"),
    ("Report an Issue", "Sorun bildir"),
    ("Quit OpenRustDive", "OpenRustDive’dan çık"),
    (
        "Unavailable in this preview",
        "Bu önizlemede kullanılamıyor",
    ),
    (
        "Personal API key   ·   Voice chat",
        "Kişisel API anahtarı   ·   Türkçe ses",
    ),
    (
        "Key saved   ·   Test connection",
        "Anahtar kayıtlı   ·   Bağlantıyı dene",
    ),
    ("Manage", "Yönet"),
    ("Set up", "Ayarla"),
    ("Cost Calculator", "Maliyet hesabı"),
    ("Input tokens", "Giriş belirteçleri"),
    ("Output tokens", "Çıkış belirteçleri"),
    ("Open AI Studio ↗", "AI Studio’yu aç ↗"),
    ("Google usage ↗", "Google kullanımı ↗"),
    ("Google project settings", "Google proje ayarları"),
    ("Google project total", "Google proje toplamı"),
    ("Usage available in AI Studio", "Kullanım AI Studio’da"),
    (
        "View usage in Google AI Studio",
        "Kullanımı Google AI Studio’da gör",
    ),
    (
        "Estimated cost   ·   This session",
        "Tahmini maliyet   ·   Bu oturum",
    ),
    ("See AI Studio", "AI Studio’ya bak"),
    (
        "Other apps, credits and taxes are not included in this estimate.",
        "Diğer uygulamalar, krediler ve vergiler tahmine dahil değildir.",
    ),
    (
        "Audio estimate in USD   ·   Example only",
        "Tahmini ses maliyeti (USD)   ·   Örnek",
    ),
    (
        "Excludes text, thinking, images and tools. No request is sent.",
        "Metin, akıl yürütme, görsel ve araçlar hariç. İstek gönderilmez.",
    ),
];
pub fn text(input: &str) -> &str {
    let tr = turkish();
    for &(en, local) in STRINGS {
        if input == en || input == local {
            return if tr { local } else { en };
        }
    }
    input
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn locale_priority() {
        for id in ["tr", "tr-TR", "TR_tr"] {
            assert!(resolve(0, id));
            assert!(!resolve(1, id));
        }
        for id in ["", "en-US", "de", "trailing"] {
            assert!(!resolve(0, id));
            assert!(resolve(2, id));
        }
    }
}

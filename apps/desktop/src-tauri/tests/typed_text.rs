//! What the user types: translated into the other person's language,
//! accounted for, and held back by a spent cap.

mod support;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyvox_core::error::ErrorCode;
use anyvox_core::metrics::cost::UsdMicros;
use anyvox_core::metrics::usage::TokenUsage;
use anyvox_core::ports::calendar::LocalDate;
use anyvox_core::ports::text_translation::{
    TextRefusal, TextTranslation, TranslatedText, TypedText,
};
use anyvox_core::ports::usage_store::UsageRecord;
use anyvox_desktop::commands::{api_key, settings, spending};
use anyvox_desktop::dto::api_keys::KeySlotDto;
use anyvox_desktop::dto::typed_translation::TypedTranslationDto;
use anyvox_desktop::error::ShellError;
use anyvox_desktop::typed_text::{MAX_CHARS, TypedTexts};
use anyvox_testkit::memory_usage::MemoryUsageStore;
use support::{KEY, Key, Rig, wait_for};

const WAIT: Duration = Duration::from_secs(5);
const TOKENS: TokenUsage = TokenUsage {
    input_tokens: 100,
    output_tokens: 10,
};

/// Keeps what it was asked; refuses the text "no" as over quota.
#[derive(Default)]
struct FakeTranslation(Mutex<Vec<TypedText>>);

impl TextTranslation for FakeTranslation {
    fn translate(&self, typed: &TypedText) -> Result<TranslatedText, TextRefusal> {
        self.0.lock().unwrap().push(typed.clone());
        if typed.text == "no" {
            return Err(TextRefusal {
                retry_after: Some(Duration::from_secs(4)),
                tokens: TOKENS,
                ..ErrorCode::QuotaExceeded.into()
            });
        }
        Ok(TranslatedText {
            text: format!("[{}]", typed.text),
            tokens: TOKENS,
        })
    }
}

fn texts() -> (Arc<FakeTranslation>, TypedTexts) {
    let fake = Arc::new(FakeTranslation::default());
    (fake.clone(), TypedTexts::new(fake))
}

fn input_tokens(rig: &Rig) -> u64 {
    let usage = rig.shell.engine().snapshot().usage;
    usage.month.tokens.input_tokens
}

#[test]
fn translates_into_the_other_language_and_counts_the_tokens() {
    let rig = Rig::start(Key::Stored);
    let (fake, texts) = texts();
    assert_eq!(
        texts.translate(&rig.shell, "  échafaudage\n"),
        Ok(TypedTranslationDto::Translated {
            text: "[échafaudage]".into()
        })
    );
    let asked = fake.0.lock().unwrap().clone();
    assert_eq!(asked[0].text, "échafaudage");
    assert_eq!(
        (asked[0].from.as_str(), asked[0].into.as_str()),
        ("fr", "en")
    );
    assert!(wait_for(WAIT, || input_tokens(&rig) == 100));
}

#[test]
fn nothing_is_sent_before_the_consent_notice_is_accepted() {
    let rig = Rig::start(Key::Stored);
    let (fake, texts) = texts();
    settings::set_consent_accepted(&rig.shell, false).unwrap();
    assert!(wait_for(WAIT, || {
        !rig.shell.engine().snapshot().settings.consent_accepted
    }));
    assert_eq!(
        texts.translate(&rig.shell, "un"),
        Err(ShellError::ConsentMissing)
    );
    assert!(fake.0.lock().unwrap().is_empty());
}

#[test]
fn a_refusal_says_why_and_how_long_to_wait() {
    let rig = Rig::start(Key::Stored);
    let (_, texts) = texts();
    assert_eq!(
        texts.translate(&rig.shell, "no"),
        Ok(TypedTranslationDto::Refused {
            code: "quota_exceeded",
            retry_after_ms: Some(4_000),
        })
    );
    assert!(wait_for(WAIT, || input_tokens(&rig) == 100));
}

#[test]
fn nothing_or_too_much_is_not_sent() {
    let rig = Rig::start(Key::Stored);
    let (fake, texts) = texts();
    for text in [String::new(), "  \n".into(), "é".repeat(MAX_CHARS + 1)] {
        assert_eq!(
            texts.translate(&rig.shell, &text),
            Err(ShellError::InvalidArgument)
        );
    }
    assert!(fake.0.lock().unwrap().is_empty());
    assert!(texts.translate(&rig.shell, &"é".repeat(MAX_CHARS)).is_ok());
}

#[test]
fn a_spent_cap_holds_texts_back_on_a_paid_key() {
    let mut record = UsageRecord::starting(LocalDate::new(2026, 11, 15).unwrap());
    record.month.cost = UsdMicros(2_000_000);
    let rig = Rig::start_with_usage(Key::Stored, MemoryUsageStore::with(record));
    let (fake, texts) = texts();
    settings::set_monthly_cap(&rig.shell, Some(1_000_000)).unwrap();
    spending::set_stop_at_cap(&rig.shell, true).unwrap();
    assert!(wait_for(WAIT, || {
        let settings = rig.shell.engine().snapshot().settings.clone();
        settings.stop_at_cap && settings.monthly_cap == Some(UsdMicros(1_000_000))
    }));
    // The free key in use spends nothing.
    texts.translate(&rig.shell, "un").unwrap();
    api_key::set_api_key(&rig.shell, KeySlotDto::Paid, KEY.to_owned()).unwrap();
    api_key::select_api_key(&rig.shell, KeySlotDto::Paid).unwrap();
    assert_eq!(
        texts.translate(&rig.shell, "deux"),
        Ok(TypedTranslationDto::Refused {
            code: "budget_reached",
            retry_after_ms: None,
        })
    );
    assert_eq!(fake.0.lock().unwrap().len(), 1);
}

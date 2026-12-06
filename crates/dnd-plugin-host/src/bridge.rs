//! Borrowed JS-to-Rust argument boundary; every conversion refusal poisons the SDK state.

use std::cell::RefCell;
use std::rc::Rc;

use rquickjs::{CString, String as JsString, Utf8};

use crate::sdk::{MAX_JOURNAL_TYPE_BYTES, SdkState};
use crate::store::MAX_KEY_BYTES;

pub(crate) fn dispatch(
    shared: &Rc<RefCell<SdkState>>,
    operation: JsString<'_>,
    first: JsString<'_>,
    second: JsString<'_>,
) -> rquickjs::Result<String> {
    let operation = argument(shared, operation, "not_json")?;
    let Ok(mut state) = shared.try_borrow_mut() else {
        return Ok(r#"{"ok":false,"code":"sdk_unavailable"}"#.to_owned());
    };
    if let Err(code) = state.preflight(operation.as_str(), 0) {
        return Ok(state.dispatch("sdk.reject", code, ""));
    }
    drop(state);
    let first = argument(
        shared,
        first,
        match operation.as_str() {
            "journal.record" => "journal_type_invalid",
            "sdk.reject" => "dice_expression_invalid",
            _ => "key_invalid",
        },
    )?;
    let mut state = shared.borrow_mut();
    let journal = operation.as_str() == "journal.record";
    if (journal && first.len() > MAX_JOURNAL_TYPE_BYTES)
        || ((operation.as_str().starts_with("store.") || operation.as_str().starts_with("cache."))
            && first.len() > MAX_KEY_BYTES)
    {
        return Ok(state.dispatch(
            "sdk.reject",
            if journal {
                "journal_type_invalid"
            } else {
                "key_invalid"
            },
            "",
        ));
    }
    drop(state);
    // CString is engine-owned; no owned Rust copy of the payload is made before this length cap.
    let second = match second.to_cstring() {
        Ok(value) => value,
        Err(error) => {
            shared.borrow_mut().dispatch("sdk.reject", "not_json", "");
            return Err(error);
        }
    };
    let decision = shared
        .borrow_mut()
        .preflight(operation.as_str(), second.len());
    if let Err(code) = decision {
        return Ok(shared.borrow_mut().dispatch("sdk.reject", code, ""));
    }
    let second = match second.validate() {
        Ok(value) => value,
        Err(error) => {
            shared.borrow_mut().dispatch("sdk.reject", "not_json", "");
            return Err(error);
        }
    };
    Ok(shared
        .borrow_mut()
        .dispatch(operation.as_str(), first.as_str(), second.as_str()))
}

fn argument<'js>(
    shared: &Rc<RefCell<SdkState>>,
    value: JsString<'js>,
    code: &'static str,
) -> rquickjs::Result<CString<'js, Utf8>> {
    match value.to_cstring().and_then(CString::validate) {
        Ok(value) => Ok(value),
        Err(error) => {
            shared.borrow_mut().dispatch("sdk.reject", code, "");
            Err(error)
        }
    }
}

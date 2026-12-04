//! Public bounded serialization contract, compared to serde's independent JSON representation.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use dnd_plugin_host::encoding::{EncodeError, encode_json, json_len};
use serde::{Serialize, Serializer};
use serde_json::json;

#[test]
fn counting_and_encoding_accept_the_exact_byte_limit_and_refuse_one_less() {
    for value in [
        json!(null),
        json!({"text":"é\n\"\\😀"}),
        json!([1, true, {}]),
    ] {
        let expected = serde_json::to_vec(&value).unwrap();
        assert_eq!(json_len(&value, expected.len()).unwrap(), expected.len());
        assert_eq!(encode_json(&value, expected.len()).unwrap(), expected);
        assert!(matches!(
            json_len(&value, expected.len() - 1),
            Err(EncodeError::TooLarge)
        ));
        assert!(matches!(
            encode_json(&value, expected.len() - 1),
            Err(EncodeError::TooLarge)
        ));
    }
}

#[test]
fn serialization_failure_is_distinct_from_a_byte_limit() {
    struct Broken;
    impl Serialize for Broken {
        fn serialize<S: Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
            Err(serde::ser::Error::custom("fixture"))
        }
    }
    assert!(matches!(
        encode_json(&Broken, 100),
        Err(EncodeError::Json(_))
    ));
    assert!(matches!(json_len(&Broken, 100), Err(EncodeError::Json(_))));
}

#[test]
fn a_large_escaped_value_cannot_make_encoding_grow_past_the_cap() {
    let value = json!("\n".repeat(100_000));
    assert!(matches!(
        encode_json(&value, 1024),
        Err(EncodeError::TooLarge)
    ));
    assert!(matches!(json_len(&value, 1024), Err(EncodeError::TooLarge)));
}

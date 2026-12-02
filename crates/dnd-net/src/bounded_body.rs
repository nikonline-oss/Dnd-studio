//! Shared successful-response byte budget; status and validation policy belongs to callers.

use crate::NetError;

pub(crate) async fn read_response(
    mut response: reqwest::Response,
    max_bytes: u64,
    oversized: NetError,
) -> Result<Vec<u8>, NetError> {
    if response
        .content_length()
        .is_some_and(|size| size > max_bytes)
    {
        return Err(oversized);
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| NetError::Transport(error.to_string()))?
    {
        let retained = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        let incoming = u64::try_from(chunk.len()).unwrap_or(u64::MAX);
        if incoming > max_bytes.saturating_sub(retained) {
            return Err(oversized);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

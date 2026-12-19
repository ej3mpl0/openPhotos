//! One user-scoped DPAPI operation per list, independent of the number of files.
use base64::{Engine, engine::general_purpose::STANDARD};
use std::io;
use windows::{
    Win32::{
        Foundation::HLOCAL,
        Security::Cryptography::{
            CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
        },
    },
    core::{Owned, PCWSTR},
};

pub(super) fn protect(paths: &str) -> io::Result<String> {
    transform(paths.as_bytes(), true).map(|data| STANDARD.encode(data))
}

pub(super) fn unprotect(encoded: &str) -> io::Result<String> {
    let data = STANDARD.decode(encoded).map_err(io::Error::other)?;
    String::from_utf8(transform(&data, false)?).map_err(io::Error::other)
}

fn transform(data: &[u8], protect: bool) -> io::Result<Vec<u8>> {
    if data.is_empty() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len().try_into().map_err(io::Error::other)?,
        pbData: data.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    let flags = CRYPTPROTECT_UI_FORBIDDEN;
    // Both calls only read input and return an owned LocalAlloc buffer. The
    // default scope is the current user. Never allow a password prompt.
    unsafe {
        if protect {
            CryptProtectData(&input, PCWSTR::null(), None, None, None, flags, &mut output)
        } else {
            CryptUnprotectData(&input, None, None, None, None, flags, &mut output)
        }
        .map_err(io::Error::other)?;
        let _memory = Owned::new(HLOCAL(output.pbData.cast()));
        if output.pbData.is_null() || output.cbData == 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec())
    }
}

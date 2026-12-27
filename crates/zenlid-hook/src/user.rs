use std::{
    mem::size_of,
    os::windows::io::{FromRawHandle, OwnedHandle},
};

use windows::{
    Win32::{
        Foundation::{E_FAIL, HANDLE, HLOCAL, LocalFree},
        Security::{
            Authorization::ConvertSidToStringSidW, GetTokenInformation, TOKEN_QUERY, TOKEN_USER,
            TokenUser,
        },
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    },
    core::{Error, PWSTR, Result},
};

pub fn user_sid() -> Result<String> {
    // SAFETY: Query the current process token. The aligned buffer is sized by
    // Windows and stays live while reading TOKEN_USER and its embedded SID.
    // The string is copied before freeing Windows' allocation.
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;
        let _owner = OwnedHandle::from_raw_handle(token.0);
        let mut bytes = 0;
        let size = GetTokenInformation(token, TokenUser, None, 0, &mut bytes);
        if bytes < size_of::<TOKEN_USER>() as u32 {
            size?;
            return Err(Error::new(
                E_FAIL,
                "The Windows user identity was unavailable",
            ));
        }
        let mut buffer = vec![0usize; (bytes as usize).div_ceil(size_of::<usize>())];
        GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            bytes,
            &mut bytes,
        )?;
        let user = &*buffer.as_ptr().cast::<TOKEN_USER>();
        let mut sid = PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &mut sid)?;
        let value = sid.to_string();
        let _ = LocalFree(Some(HLOCAL(sid.0.cast())));
        Ok(value?)
    }
}

use std::ffi::c_void;
use std::ptr;

use crate::win32::wide_null;

// Minimal synchronous HTTPS client using built-in Windows WinHTTP (winhttp.dll).
// Zero external TLS/async crates, zero idle connections, runs only on-demand on a worker thread.

type HINTERNET = *mut c_void;

const WINHTTP_ACCESS_TYPE_DEFAULT_PROXY: u32 = 0;
const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;
const WINHTTP_ADDREQ_FLAG_ADD: u32 = 0x2000_0000;
const INTERNET_DEFAULT_HTTPS_PORT: u16 = 443;

#[link(name = "winhttp")]
extern "system" {
    fn WinHttpOpen(
        pszAgentW: *const u16,
        dwAccessType: u32,
        pszProxyW: *const u16,
        pszProxyBypassW: *const u16,
        dwFlags: u32,
    ) -> HINTERNET;
    fn WinHttpConnect(
        hSession: HINTERNET,
        pswzServerName: *const u16,
        nServerPort: u16,
        dwReserved: u32,
    ) -> HINTERNET;
    fn WinHttpOpenRequest(
        hConnect: HINTERNET,
        pwszVerb: *const u16,
        pwszObjectName: *const u16,
        pwszVersion: *const u16,
        pwszReferrer: *const u16,
        ppwszAcceptTypes: *const *const u16,
        dwFlags: u32,
    ) -> HINTERNET;
    fn WinHttpSetTimeouts(
        hInternet: HINTERNET,
        nResolveTimeout: i32,
        nConnectTimeout: i32,
        nSendTimeout: i32,
        nReceiveTimeout: i32,
    ) -> i32;
    fn WinHttpAddRequestHeaders(
        hRequest: HINTERNET,
        lpszHeaders: *const u16,
        dwHeadersLength: u32,
        dwModifiers: u32,
    ) -> i32;
    fn WinHttpSendRequest(
        hRequest: HINTERNET,
        lpszHeaders: *const u16,
        dwHeadersLength: u32,
        lpOptional: *mut c_void,
        dwOptionalLength: u32,
        dwTotalLength: u32,
        dwContext: usize,
    ) -> i32;
    fn WinHttpReceiveResponse(hRequest: HINTERNET, lpReserved: *mut c_void) -> i32;
    fn WinHttpQueryHeaders(
        hRequest: HINTERNET,
        dwInfoLevel: u32,
        pwszName: *const u16,
        lpBuffer: *mut c_void,
        lpdwBufferLength: *mut u32,
        lpdwIndex: *mut u32,
    ) -> i32;
    fn WinHttpQueryDataAvailable(hRequest: HINTERNET, lpdwNumberOfBytesAvailable: *mut u32) -> i32;
    fn WinHttpReadData(
        hRequest: HINTERNET,
        lpBuffer: *mut c_void,
        dwNumberOfBytesToRead: u32,
        lpdwNumberOfBytesRead: *mut u32,
    ) -> i32;
    fn WinHttpCloseHandle(hInternet: HINTERNET) -> i32;
}

pub struct HttpResponse {
    pub status: u32,
    pub body: String,
}

pub fn sanitize_header_value(val: &str) -> String {
    val.trim().chars().filter(|&c| c != '\r' && c != '\n').collect()
}

pub fn post_json_bytes(
    host: &str,
    path: &str,
    bearer: &str,
    json_body: &str,
) -> Result<(u32, Vec<u8>), String> {
    let headers = format!(
        "Content-Type: application/json\r\nAuthorization: Bearer {}\r\n",
        sanitize_header_value(bearer)
    );
    post_raw_bytes(host, path, &headers, json_body.as_bytes())
}

pub fn post_json_custom(
    host: &str,
    path: &str,
    extra_headers: &str,
    json_body: &str,
) -> Result<HttpResponse, String> {
    let (status, bytes) = post_raw_bytes(host, path, extra_headers, json_body.as_bytes())?;
    Ok(HttpResponse {
        status,
        body: String::from_utf8_lossy(&bytes).into_owned(),
    })
}

pub fn post_azure_ssml_bytes(
    host: &str,
    path: &str,
    subscription_key: &str,
    output_format: &str,
    ssml: &str,
) -> Result<(u32, Vec<u8>), String> {
    let headers = format!(
        "Content-Type: application/ssml+xml\r\n\
         Ocp-Apim-Subscription-Key: {}\r\n\
         X-Microsoft-OutputFormat: {}\r\n",
        sanitize_header_value(subscription_key),
        sanitize_header_value(output_format)
    );
    post_raw_bytes(host, path, &headers, ssml.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_header_crlf_injection() {
        assert_eq!(sanitize_header_value("  abc\r\nInjected: 1\n "), "abcInjected: 1");
        assert_eq!(sanitize_header_value("gsk_clean123"), "gsk_clean123");
    }
}

const MAX_RESPONSE_BYTES: usize = 16 * 1024 * 1024; // 16 MB safety cap

struct HInternetGuard(HINTERNET);

impl Drop for HInternetGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn post_raw_bytes(
    host: &str,
    path: &str,
    extra_headers: &str,
    body: &[u8],
) -> Result<(u32, Vec<u8>), String> {
    unsafe {
        let agent = wide_null("Laila/0.4");
        let h_session = HInternetGuard(WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            ptr::null(),
            ptr::null(),
            0,
        ));
        if h_session.0.is_null() {
            return Err("WinHttpOpen failed".to_string());
        }
        let _ = WinHttpSetTimeouts(h_session.0, 8000, 10000, 20000, 30000);

        let w_host = wide_null(host);
        let h_conn = HInternetGuard(WinHttpConnect(
            h_session.0,
            w_host.as_ptr(),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        ));
        if h_conn.0.is_null() {
            return Err("WinHttpConnect failed".to_string());
        }

        let w_verb = wide_null("POST");
        let w_path = wide_null(path);
        let h_req = HInternetGuard(WinHttpOpenRequest(
            h_conn.0,
            w_verb.as_ptr(),
            w_path.as_ptr(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            WINHTTP_FLAG_SECURE,
        ));
        if h_req.0.is_null() {
            return Err("WinHttpOpenRequest failed".to_string());
        }

        let w_headers = wide_null(extra_headers);
        let _ = WinHttpAddRequestHeaders(
            h_req.0,
            w_headers.as_ptr(),
            u32::MAX,
            WINHTTP_ADDREQ_FLAG_ADD,
        );

        let sent = WinHttpSendRequest(
            h_req.0,
            ptr::null(),
            0,
            body.as_ptr() as *mut c_void,
            body.len() as u32,
            body.len() as u32,
            0,
        );
        if sent == 0 {
            return Err("Network request failed (check internet connection)".to_string());
        }

        if WinHttpReceiveResponse(h_req.0, ptr::null_mut()) == 0 {
            return Err("No response from server".to_string());
        }

        let mut status: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        let _ = WinHttpQueryHeaders(
            h_req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            ptr::null(),
            &mut status as *mut u32 as *mut c_void,
            &mut status_len,
            ptr::null_mut(),
        );

        let mut resp_bytes: Vec<u8> = Vec::new();
        loop {
            let mut avail: u32 = 0;
            if WinHttpQueryDataAvailable(h_req.0, &mut avail) == 0 || avail == 0 {
                break;
            }
            let remaining = MAX_RESPONSE_BYTES.saturating_sub(resp_bytes.len());
            if remaining == 0 {
                break;
            }
            let to_read = (avail as usize).min(remaining) as u32;
            let start = resp_bytes.len();
            resp_bytes.resize(start + to_read as usize, 0);
            let mut read: u32 = 0;
            if WinHttpReadData(
                h_req.0,
                resp_bytes[start..].as_mut_ptr() as *mut c_void,
                to_read,
                &mut read,
            ) == 0
            {
                resp_bytes.truncate(start);
                break;
            }
            resp_bytes.truncate(start + read as usize);
        }

        Ok((status, resp_bytes))
    }
}

pub fn post_json(host: &str, path: &str, bearer: &str, json_body: &str) -> Result<HttpResponse, String> {
    let (status, bytes) = post_json_bytes(host, path, bearer, json_body)?;
    Ok(HttpResponse {
        status,
        body: String::from_utf8_lossy(&bytes).into_owned(),
    })
}

/// Minimal HTTPS GET request (used on-demand for live weather / web facts).
pub fn get_text(host: &str, path: &str) -> Result<HttpResponse, String> {
    unsafe {
        let agent = wide_null("Laila/0.4");
        let h_session = HInternetGuard(WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            ptr::null(),
            ptr::null(),
            0,
        ));
        if h_session.0.is_null() {
            return Err("WinHttpOpen failed".to_string());
        }
        let _ = WinHttpSetTimeouts(h_session.0, 5000, 6000, 6000, 8000);

        let w_host = wide_null(host);
        let h_conn = HInternetGuard(WinHttpConnect(
            h_session.0,
            w_host.as_ptr(),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        ));
        if h_conn.0.is_null() {
            return Err("WinHttpConnect failed".to_string());
        }

        let w_verb = wide_null("GET");
        let w_path = wide_null(path);
        let h_req = HInternetGuard(WinHttpOpenRequest(
            h_conn.0,
            w_verb.as_ptr(),
            w_path.as_ptr(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            WINHTTP_FLAG_SECURE,
        ));
        if h_req.0.is_null() {
            return Err("WinHttpOpenRequest failed".to_string());
        }

        if WinHttpSendRequest(h_req.0, ptr::null(), 0, ptr::null_mut(), 0, 0, 0) == 0 {
            return Err("GET request failed".to_string());
        }
        if WinHttpReceiveResponse(h_req.0, ptr::null_mut()) == 0 {
            return Err("No response".to_string());
        }

        let mut status: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        let _ = WinHttpQueryHeaders(
            h_req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            ptr::null(),
            &mut status as *mut u32 as *mut c_void,
            &mut status_len,
            ptr::null_mut(),
        );

        let mut resp_bytes: Vec<u8> = Vec::new();
        let cap: usize = 256 * 1024; // 256 KB cap for web/API summaries
        loop {
            let mut avail: u32 = 0;
            if WinHttpQueryDataAvailable(h_req.0, &mut avail) == 0 || avail == 0 {
                break;
            }
            let remaining = cap.saturating_sub(resp_bytes.len());
            if remaining == 0 {
                break;
            }
            let to_read = (avail as usize).min(remaining) as u32;
            let start = resp_bytes.len();
            resp_bytes.resize(start + to_read as usize, 0);
            let mut read: u32 = 0;
            if WinHttpReadData(
                h_req.0,
                resp_bytes[start..].as_mut_ptr() as *mut c_void,
                to_read,
                &mut read,
            ) == 0
            {
                resp_bytes.truncate(start);
                break;
            }
            resp_bytes.truncate(start + read as usize);
        }

        Ok(HttpResponse {
            status,
            body: String::from_utf8_lossy(&resp_bytes).into_owned(),
        })
    }
}

pub fn post_multipart_wav(
    host: &str,
    path: &str,
    bearer: &str,
    model: &str,
    language: &str,
    prompt: &str,
    wav_bytes: &[u8],
) -> Result<HttpResponse, String> {
    let boundary = "----LailaVoiceBoundary7F9A2C";
    let mut body = Vec::with_capacity(wav_bytes.len() + 768);

    body.extend_from_slice(
        format!(
            "--{}\r\nContent-Disposition: form-data; name=\"model\"\r\n\r\n{}\r\n",
            boundary, model
        )
        .as_bytes(),
    );
    body.extend_from_slice(
        format!(
            "--{}\r\nContent-Disposition: form-data; name=\"response_format\"\r\n\r\njson\r\n",
            boundary
        )
        .as_bytes(),
    );
    body.extend_from_slice(
        format!(
            "--{}\r\nContent-Disposition: form-data; name=\"temperature\"\r\n\r\n0\r\n",
            boundary
        )
        .as_bytes(),
    );
    if !language.is_empty() && language != "auto" {
        body.extend_from_slice(
            format!(
                "--{}\r\nContent-Disposition: form-data; name=\"language\"\r\n\r\n{}\r\n",
                boundary, language
            )
            .as_bytes(),
        );
    }
    if !prompt.is_empty() {
        body.extend_from_slice(
            format!(
                "--{}\r\nContent-Disposition: form-data; name=\"prompt\"\r\n\r\n{}\r\n",
                boundary, prompt
            )
            .as_bytes(),
        );
    }
    body.extend_from_slice(
        format!(
            "--{}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"speech.wav\"\r\nContent-Type: audio/wav\r\n\r\n",
            boundary
        )
        .as_bytes(),
    );
    body.extend_from_slice(wav_bytes);
    body.extend_from_slice(format!("\r\n--{}--\r\n", boundary).as_bytes());

    let headers = format!(
        "Content-Type: multipart/form-data; boundary={}\r\nAuthorization: Bearer {}\r\n",
        boundary, bearer
    );
    let (status, bytes) = post_raw_bytes(host, path, &headers, &body)?;
    Ok(HttpResponse {
        status,
        body: String::from_utf8_lossy(&bytes).into_owned(),
    })
}

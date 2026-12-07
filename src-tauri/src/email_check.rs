//! Sign-up's email check: whether an address's domain takes mail at all (it publishes MX records, and not the
//! "null MX" that says it never does). Asked of Windows' own DNS resolver, so the address never leaves this PC.
//! Whether the mailbox itself exists only the confirmation code can tell; this catches made-up and mistyped domains.

use windows::core::PCWSTR;
use windows::Win32::NetworkManagement::Dns::{DnsFree, DnsFreeRecordList, DnsQuery_W, DNS_QUERY_STANDARD, DNS_RECORDA, DNS_TYPE_MX};

const DNS_ERROR_RCODE_NAME_ERROR: u32 = 9003; // no such domain
const DNS_INFO_NO_RECORDS: u32 = 9501; // the domain exists, without MX records

/// Some(true): takes mail. Some(false): no such domain, or no mail servers. None: couldn't ask (offline, timeout).
pub fn domain_takes_mail(domain: &str) -> Option<bool> {
    let d = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    if d.is_empty() || d.len() > 253 || !d.contains('.') || !d.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.') {
        return Some(false);
    }
    let wide: Vec<u16> = d.encode_utf16().chain(std::iter::once(0)).collect();
    let mut results: *mut DNS_RECORDA = std::ptr::null_mut();
    let status = unsafe { DnsQuery_W(PCWSTR(wide.as_ptr()), DNS_TYPE_MX, DNS_QUERY_STANDARD, None, &mut results, None) };
    let code = status.0 as u32;
    if code == DNS_ERROR_RCODE_NAME_ERROR || code == DNS_INFO_NO_RECORDS {
        return Some(false);
    }
    if code != 0 {
        return None;
    }
    let mut takes = false;
    let mut cur = results;
    while !cur.is_null() {
        let r = unsafe { &*cur };
        if r.wType == DNS_TYPE_MX.0 {
            // DnsQuery_W fills the wide-string form of the record: the exchange's name is UTF-16
            let name = unsafe { PCWSTR(r.Data.MX.pNameExchange.0 as *const u16).to_string() }.unwrap_or_default();
            // "." (or empty) is RFC 7505's null MX: this domain accepts no mail
            if !name.trim_end_matches('.').is_empty() {
                takes = true;
                break;
            }
        }
        cur = r.pNext;
    }
    if !results.is_null() {
        unsafe { DnsFree(Some(results as *const _), DnsFreeRecordList) };
    }
    Some(takes)
}

#[tauri::command]
pub async fn email_domain_check(domain: String) -> Option<bool> {
    tauri::async_runtime::spawn_blocking(move || domain_takes_mail(&domain)).await.ok().flatten()
}

#[cfg(test)]
mod tests {
    #[test]
    fn rejects_malformed() {
        assert_eq!(super::domain_takes_mail("no-dot"), Some(false));
        assert_eq!(super::domain_takes_mail("bad_char!.com"), Some(false));
    }

    /// needs the internet: `cargo test email_check -- --ignored`
    #[test]
    #[ignore]
    fn asks_dns() {
        assert_eq!(super::domain_takes_mail("gmail.com"), Some(true));
        assert_eq!(super::domain_takes_mail("furrvi-no-such-domain-7f3k2.com"), Some(false));
    }
}

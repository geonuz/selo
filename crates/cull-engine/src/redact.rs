//! Text safe to keep in a log file or show in copied diagnostics:
//! strips local user home folders and URL query strings.

use std::path::PathBuf;

const REDACTED: &str = "<redacted>";

/// `text` without user folder names or URL query strings.
pub fn redact(text: &str) -> String {
    let out = redact_home(text);
    let out = redact_user_folders(&out);
    redact_queries(&out)
}

fn redact_home(text: &str) -> String {
    let homes = ["HOME", "USERPROFILE"].into_iter().filter_map(std::env::var_os).map(PathBuf::from);
    let mut out = text.to_string();
    for home in homes {
        let home = home.to_string_lossy().trim_end_matches(['/', '\\']).to_string();
        if home.len() > 3 {
            out = out.replace(&home, "~").replace(&home.replace('\\', "/"), "~");
        }
    }
    out
}

fn redact_user_folders(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    loop {
        let found = ["/Users/", "/home/", "\\Users\\", "\\users\\"]
            .iter()
            .filter_map(|p| rest.find(p).map(|i| (i, p.len())))
            .min();
        let Some((i, len)) = found else {
            out.push_str(rest);
            return out;
        };
        let b = rest.as_bytes();
        let drive = i >= 2 && b[i - 1] == b':' && b[i - 2].is_ascii_alphabetic();
        let start = if drive { i - 2 } else { i };
        out.push_str(&rest[..start]);
        let after = &rest[i + len..];
        let end = after.find(['/', '\\', '\n', '"', '\'']).unwrap_or(after.len());
        out.push('~');
        rest = &after[end..];
    }
}

fn redact_queries(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    loop {
        let found = ["https://", "http://"].iter().filter_map(|p| rest.find(p)).min();
        let Some(i) = found else {
            out.push_str(rest);
            return out;
        };
        let url_end =
            rest[i..].find(|c: char| c.is_whitespace() || "\"'()<>[]{},".contains(c)).map_or(rest.len(), |e| i + e);
        let url = &rest[i..url_end];
        out.push_str(&rest[..i]);
        match url.find('?') {
            Some(q) => {
                out.push_str(&url[..=q]);
                out.push_str(REDACTED);
            }
            None => out.push_str(url),
        }
        rest = &rest[url_end..];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_folders_and_queries_are_redacted() {
        assert_eq!(redact(r"C:\Users\Camille Dupont\AppData\Roaming\x.onnx"), r"~\AppData\Roaming\x.onnx");
        assert_eq!(redact("/home/camille/.local/share/x"), "~/.local/share/x");
        assert_eq!(
            redact("GET https://models.example/a.onnx?sig=abc failed"),
            "GET https://models.example/a.onnx?<redacted> failed"
        );
        assert_eq!(redact("dinov2-b14-fp32: wrong results"), "dinov2-b14-fp32: wrong results");
    }

    #[test]
    fn non_ascii_text_around_paths() {
        assert_eq!(redact(r"오류: C:\Users\홍길동\AppData\x.onnx"), r"오류: ~\AppData\x.onnx");
        assert_eq!(redact("https://exemple.fr/é?ç=😀 fin"), "https://exemple.fr/é?<redacted> fin");
        assert_eq!(redact(""), "");
    }
}

//! Documents handed to the studio: retouching order (CSV) and contact sheet (HTML).

use super::Item;
use base64::Engine as _;
use cull_types::SelectionStage;

fn stage_label(stage: SelectionStage, is_ko: bool) -> &'static str {
    if is_ko {
        match stage {
            SelectionStage::None => "선택",
            SelectionStage::Shortlist => "1차 찜",
            SelectionStage::Final => "최종 확정",
        }
    } else {
        match stage {
            SelectionStage::None => "Selected",
            SelectionStage::Shortlist => "Shortlist",
            SelectionStage::Final => "Final",
        }
    }
}

pub(super) fn csv_escape(field: &str) -> String {
    // Prevent Excel formula evaluation for retouching notes like "-5kg 팔뚝" or "+밝게".
    let safe: std::borrow::Cow<'_, str> =
        if field.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{field}").into() } else { field.into() };
    if safe.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe.into_owned()
    }
}

pub(super) fn build_retouch_csv(
    items: &[&Item],
    is_ko: bool,
) -> String {
    let header = if is_ko {
        "\u{FEFF}No,파일명,원본경로,단계,별점,보정요청사항\r\n"
    } else {
        "\u{FEFF}No,FileName,Path,Stage,Rating,RetouchNote\r\n"
    };
    let mut out = String::from(header);
    for (idx, (asset, _, mark, _, _)) in items.iter().enumerate() {
        let file_name = asset
            .primary
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| asset.rel_path.clone());
        let fields = [
            (idx + 1).to_string(),
            csv_escape(&file_name),
            csv_escape(&asset.rel_path),
            csv_escape(stage_label(mark.stage, is_ko)),
            mark.rating.to_string(),
            csv_escape(&mark.retouch_note),
        ];
        out.push_str(&fields.join(","));
        out.push_str("\r\n");
    }
    out
}

fn html_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

pub(super) fn build_contact_sheet(
    project_name: &str,
    target_count: Option<u32>,
    items: &[&Item],
    is_ko: bool,
) -> String {
    let quota = target_count
        .map(|n| if is_ko { format!(" / 목표 {n}장") } else { format!(" / target {n}") })
        .unwrap_or_default();
    let lang = if is_ko { "ko" } else { "en" };
    let sheet_suffix = if is_ko { "selo 셀렉 시트" } else { "selo contact sheet" };
    let summary_label = if is_ko {
        format!("선택 {}장{quota} · selo", items.len())
    } else {
        format!("Selected {}{quota} · selo", items.len())
    };
    let mut cards = String::new();
    for (idx, (asset, _, mark, _, thumb)) in items.iter().enumerate() {
        let file_name = asset
            .primary
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| asset.rel_path.clone());
        let img_html = thumb
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .map(|bytes| {
                let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
                format!("<img src=\"data:image/jpeg;base64,{b64}\" alt=\"{}\" />", html_escape(&file_name))
            })
            .unwrap_or_else(|| "<div class=\"ph\">No preview</div>".to_string());
        let note_html = if mark.retouch_note.trim().is_empty() {
            String::new()
        } else {
            format!("<p class=\"note\">{}</p>", html_escape(mark.retouch_note.trim()))
        };
        let badge = if mark.stage != SelectionStage::None {
            format!("<span class=\"badge\">{}</span>", html_escape(stage_label(mark.stage, is_ko)))
        } else {
            String::new()
        };
        cards.push_str(&format!(
            "<article class=\"card\"><div class=\"thumb\">{img_html}<span class=\"idx\">#{}</span>{badge}</div><div class=\"meta\"><div class=\"name\">{}</div>{note_html}</div></article>\n",
            idx + 1,
            html_escape(&file_name),
        ));
    }
    format!(
        r#"<!DOCTYPE html>
<html lang="{lang}">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>{title} — {sheet_suffix}</title>
<style>
  * {{ box-sizing: border-box; }}
  body {{ margin: 0; padding: 28px; font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", "Malgun Gothic", sans-serif; background: #fafafa; color: #18181b; }}
  header {{ display: flex; justify-content: space-between; align-items: baseline; border-bottom: 1px solid #e4e4e7; padding-bottom: 14px; margin-bottom: 22px; }}
  h1 {{ margin: 0; font-size: 20px; font-weight: 700; }}
  .summary {{ font-size: 13px; color: #52525b; }}
  .grid {{ display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 14px; }}
  .card {{ background: #fff; border: 1px solid #e4e4e7; border-radius: 10px; overflow: hidden; break-inside: avoid; }}
  .thumb {{ position: relative; aspect-ratio: 4 / 3; background: #f4f4f5; display: flex; align-items: center; justify-content: center; overflow: hidden; }}
  .thumb img {{ width: 100%; height: 100%; object-fit: contain; }}
  .ph {{ font-size: 11px; color: #a1a1aa; }}
  .idx {{ position: absolute; left: 6px; top: 6px; background: rgba(0,0,0,0.68); color: #fff; font-size: 10px; font-weight: 600; padding: 2px 6px; border-radius: 999px; }}
  .badge {{ position: absolute; right: 6px; top: 6px; background: #dfa24e; color: #16110b; font-size: 10px; font-weight: 700; padding: 2px 7px; border-radius: 999px; }}
  .meta {{ padding: 8px 10px; }}
  .name {{ font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 11px; font-weight: 600; word-break: break-all; }}
  .note {{ margin: 5px 0 0; font-size: 11px; color: #8a5414; background: #fdf6ea; padding: 4px 6px; border-radius: 6px; line-height: 1.35; }}
  @media print {{ body {{ padding: 10px; background: #fff; }} .grid {{ grid-template-columns: repeat(4, 1fr); gap: 8px; }} }}
</style>
</head>
<body>
<header>
  <h1>{title}</h1>
  <div class="summary">{summary_label}</div>
</header>
<main class="grid">
{cards}
</main>
</body>
</html>
"#,
        lang = lang,
        title = html_escape(project_name),
        sheet_suffix = html_escape(sheet_suffix),
        summary_label = html_escape(&summary_label),
        cards = cards
    )
}

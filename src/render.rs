use gtk::glib;
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd, html};

const COPY: &str = "downmark-copy:";

pub fn to_html(markdown: &str) -> String {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_FOOTNOTES;
    let mut events = Vec::new();
    let mut code: Option<String> = None;
    for event in Parser::new_ext(markdown, options) {
        match &event {
            Event::Start(Tag::CodeBlock(_)) => {
                code = Some(String::new());
                events.push(Event::Html("<div class=\"code\">".into()));
            }
            Event::Text(text) => {
                if let Some(code) = &mut code {
                    code.push_str(text);
                }
            }
            _ => {}
        }
        let end = matches!(event, Event::End(TagEnd::CodeBlock));
        events.push(event);
        if end && let Some(text) = code.take() {
            let href = glib::Uri::escape_string(&text, None, false);
            events.push(Event::Html(format!("<a class=\"copy\" href=\"{COPY}{href}\">Copy</a></div>").into()));
        }
    }
    let mut out = String::with_capacity(markdown.len() * 3 / 2);
    html::push_html(&mut out, events.into_iter());
    out
}

const STYLE: &str = "
:root { color-scheme: light dark; }
body { font: 16px/1.6 sans-serif; max-width: 860px; margin: 0 auto; }
pre, code { font-family: monospace; background: rgba(127,127,127,.15); border-radius: 4px; }
code { padding: .1em .3em; }
pre { padding: 12px; overflow-x: auto; }
pre code { padding: 0; background: none; }
table { border-collapse: collapse; }
th, td { border: 1px solid rgba(127,127,127,.4); padding: 4px 10px; }
blockquote { margin: 0; padding-left: 1em; border-left: 4px solid rgba(127,127,127,.4); opacity: .85; }
img { max-width: 100%; }
.footnote-definition { font-size: .9em; margin-top: 1em; }
.footnote-definition p { display: inline; }
.code { position: relative; margin: 1em 0; }
.code > pre { margin: 0; }
.copy { position: absolute; top: 6px; right: 6px; padding: 2px 8px; font: 12px sans-serif; border-radius: 4px; background: rgba(127,127,127,.25); color: inherit; text-decoration: none; opacity: 0; }
.code:hover .copy { opacity: 1; }
@media print { :root { color-scheme: light; } .copy { display: none; } }
a { color: #3584e4; }
::highlight(find) { color: #000; background: #f6d32d; }
::highlight(find-current) { color: #000; background: #ff7800; }
";

const FIND: &str = "(function (query, step) {
  const s = window.findState || (window.findState = { i: -1, ranges: [] });
  if (step === 0) {
    s.i = -1;
    s.ranges = [];
    const needle = query.toLowerCase();
    const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let node; needle && (node = walk.nextNode());) {
      const hay = node.data.toLowerCase();
      for (let at = hay.indexOf(needle); at >= 0; at = hay.indexOf(needle, at + needle.length)) {
        const range = new Range();
        range.setStart(node, at);
        range.setEnd(node, at + needle.length);
        s.ranges.push(range);
      }
    }
  }
  const n = s.ranges.length;
  s.i = n ? (((step === 0 ? 0 : s.i + step) % n) + n) % n : -1;
  const current = s.ranges[s.i];
  CSS.highlights.set('find', new Highlight(...s.ranges));
  CSS.highlights.set('find-current', current ? new Highlight(current) : new Highlight());
  if (current) current.startContainer.parentElement.scrollIntoView({ block: 'center' });
})";

pub const TOP_MARGIN: i32 = 8;

pub fn page(body: &str) -> String {
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><style>{STYLE}\
         body {{ padding: {TOP_MARGIN}px 24px 24px; }}\
         body > :first-child {{ margin-top: 0; }}</style></head><body>{body}</body></html>"
    )
}

pub fn copied_text(uri: &str) -> Option<String> {
    let text = uri.strip_prefix(COPY)?;
    glib::Uri::unescape_string(text, None::<&str>).map(Into::into)
}

pub fn update_script(body: &str) -> String {
    format!("document.body.innerHTML = {};", serde_json::Value::from(body))
}

/// Highlights matches of `query` in the preview. `step` 0 starts a new search, 1 and -1 move to the next or previous match.
pub fn find_script(query: &str, step: i32) -> String {
    format!("{FIND}({}, {step});", serde_json::Value::from(query))
}

#[cfg(test)]
mod tests {
    use super::{copied_text, find_script, page, to_html, update_script};

    #[test]
    fn code_block_gets_copy_link_with_its_text() {
        let html = to_html("```rust\nlet a = \"x\" & 1;\n```");
        assert!(html.starts_with(r#"<div class="code">"#));
        assert!(html.contains(r#"<pre><code class="language-rust">"#));
        assert!(html.contains(r#"<a class="copy" href="downmark-copy:let%20a%20%3D%20%22x%22%20%26%201%3B%0A">Copy</a></div>"#));
    }

    #[test]
    fn copy_link_decodes_back_to_the_code() {
        let code = "if a < b && c != \"d\" {\n\tprintln!(\"ü %20\");\n}\n";
        let html = to_html(&format!("```\n{code}```"));
        let href = html.split("href=\"").nth(1).unwrap().split('"').next().unwrap();
        assert_eq!(copied_text(href).as_deref(), Some(code));
    }

    #[test]
    fn other_links_are_not_copy_links() {
        assert_eq!(copied_text("https://example.com"), None);
    }


    #[test]
    fn renders_heading() {
        assert_eq!(to_html("# Hi"), "<h1>Hi</h1>\n");
    }

    #[test]
    fn renders_table() {
        let html = to_html("| a | b |\n|---|---|\n| 1 | 2 |");
        assert!(html.contains("<table>"));
        assert!(html.contains("<td>2</td>"));
    }

    #[test]
    fn renders_task_list() {
        let html = to_html("- [x] done\n- [ ] todo");
        assert!(html.contains(r#"<input disabled="" type="checkbox" checked=""/>"#));
        assert!(html.contains(r#"<input disabled="" type="checkbox"/>"#));
    }

    #[test]
    fn renders_fenced_code_with_language() {
        let html = to_html("```rust\nfn main() {}\n```");
        assert!(html.contains(r#"<code class="language-rust">fn main() {}"#));
    }

    #[test]
    fn renders_strikethrough() {
        assert_eq!(to_html("~~old~~"), "<p><del>old</del></p>\n");
    }

    #[test]
    fn update_script_embeds_html_as_json_string() {
        let html = "<p>\"quote\" `tick` </script>\n</p>";
        let script = update_script(html);
        let literal = script
            .strip_prefix("document.body.innerHTML = ")
            .and_then(|s| s.strip_suffix(';'))
            .unwrap();
        assert_eq!(serde_json::from_str::<String>(literal).unwrap(), html);
    }

    #[test]
    fn page_first_line_starts_at_editor_top_margin() {
        let html = page("");
        assert!(html.contains(&format!("padding: {}px 24px 24px", super::TOP_MARGIN)));
        assert!(html.contains("body > :first-child { margin-top: 0; }"));
    }

    #[test]
    fn page_prints_in_light_colors() {
        assert!(page("").contains(".code { position: relative; margin: 1em 0; }
.code > pre { margin: 0; }
.copy { position: absolute; top: 6px; right: 6px; padding: 2px 8px; font: 12px sans-serif; border-radius: 4px; background: rgba(127,127,127,.25); color: inherit; text-decoration: none; opacity: 0; }
.code:hover .copy { opacity: 1; }
@media print { :root { color-scheme: light; } .copy { display: none; } }"));
    }

    #[test]
    fn search_matches_have_black_text() {
        let html = page("");
        assert!(html.contains("::highlight(find) { color: #000; background: #f6d32d; }"));
        assert!(html.contains("::highlight(find-current) { color: #000; background: #ff7800; }"));
    }

    #[test]
    fn find_script_embeds_query_as_json_and_step() {
        let script = find_script("a\"</b>", -1);
        assert!(script.ends_with(r#"})("a\"</b>", -1);"#));
        assert!(script.contains("CSS.highlights.set('find'"));
    }

    #[test]
    fn page_contains_body_html() {
        assert!(page("<h1>Hi</h1>").contains("<body><h1>Hi</h1></body>"));
    }

    #[test]
    fn escapes_html_in_code() {
        assert!(to_html("`<script>`").contains("&lt;script&gt;"));
    }
}

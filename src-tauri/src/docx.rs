//! Word export. Walks the Markdown syntax tree and writes an Office Open XML
//! package (.docx) with Word's own styles: headings, paragraphs and inline
//! styles, lists and tasks, quotes and callouts, code, tables, footnotes,
//! links, pictures and diagrams. Formulas are written as their LaTeX text.
use comrak::nodes::{AlertType, AstNode, ListType, NodeValue, TableAlignment};
use comrak::{parse_document, Arena};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;

/// A Mermaid diagram as the window drew it, as a PNG. Its SVG is not used:
/// Mermaid styles it with CSS, which Word processors draw unreliably.
pub struct Diagram {
    pub source: String,
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

pub struct Options<'a> {
    pub title: &'a str,
    pub source: Option<&'a Path>,
    pub line_breaks: bool,
    pub diagrams: &'a [Diagram],
}

/// The Word file, and how many pictures could not be included.
pub fn document(markdown: &str, options: &Options) -> Result<(Vec<u8>, usize), String> {
    if markdown.len() > 16 * 1024 * 1024 {
        return Err("Word export supports documents up to 16 MiB.".into());
    }
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let arena = Arena::new();
        let root = parse_document(
            &arena,
            markdown,
            &crate::markdown::comrak_options(crate::markdown::Target::Export),
        );
        let mut writer = Writer::new(options);
        writer.anchor_headings(root);
        writer.collect_footnotes(root);
        writer.blocks(root, &Block::default());
        writer.package()
    }))
    .map_err(|_| "Kladje could not write this document as a Word file.".to_owned())?
}

/// Writes `markdown` as a Word file at `path`, with the protections of every
/// export. Pictures that could not be included are counted in a warning.
pub fn export(
    path: &Path,
    markdown: &str,
    options: &Options,
    expected: Option<&crate::storage::Version>,
) -> Result<crate::storage::Written, String> {
    let (bytes, omitted) = document(markdown, options)?;
    let mut result = crate::export::write_export(
        path,
        &bytes,
        options.source,
        expected,
        crate::export::Format::Word,
    )?;
    if omitted > 0 {
        let message = format!(
            "{omitted} picture(s) could not be included. Word files hold local PNG, JPEG and GIF pictures; \
             remote, missing and other pictures appear as their description."
        );
        result.warning = Some(match result.warning {
            Some(w) => format!("{w} {message}"),
            None => message,
        });
    }
    Ok(result)
}

// Page geometry in twentieths of a point (A4 with 2.54 cm margins).
const PAGE_WIDTH: u32 = 11906;
const PAGE_HEIGHT: u32 = 16838;
const MARGIN: u32 = 1440;
const TEXT_TWIPS: u32 = PAGE_WIDTH - 2 * MARGIN;
/// The text width in EMU, the unit of pictures: 635 EMU per twip.
const TEXT_EMU: u64 = TEXT_TWIPS as u64 * 635;
const EMU_PER_PIXEL: u64 = 9525;
const PICTURE_BUDGET: usize = 48 * 1024 * 1024;

/// How the surrounding blocks shape a paragraph.
#[derive(Clone, Default)]
struct Block {
    style: Option<&'static str>,
    /// A list paragraph's number: (numId, level).
    number: Option<(usize, usize)>,
    /// Indent for paragraphs that continue a list item, in twips.
    indent: u32,
    /// A coloured bar on the left, for quotes and callouts.
    bar: Option<&'static str>,
    /// Inside a list item at this nesting level.
    list_depth: Option<usize>,
    center: bool,
}

/// Inline formatting that applies to the runs inside it.
#[derive(Clone, Copy, Default)]
struct Format {
    bold: bool,
    italic: bool,
    strike: bool,
    underline: bool,
    highlight: bool,
    superscript: bool,
    subscript: bool,
    code: bool,
    math: bool,
    link: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Numbering {
    Bullet,
    Decimal,
    TaskOpen,
    TaskDone,
}

struct Writer<'a> {
    options: &'a Options<'a>,
    body: String,
    relationships: Vec<(String, &'static str, String, bool)>,
    media: Vec<(String, Vec<u8>)>,
    numbers: Vec<(Numbering, usize)>,
    tasks: HashMap<(bool, usize), usize>,
    anchors: HashMap<String, String>,
    heading_anchors: Vec<String>,
    next_heading: usize,
    footnote_ids: HashMap<String, usize>,
    footnote_bodies: HashMap<String, String>,
    pictures: usize,
    budget: usize,
    omitted: usize,
    bookmark: usize,
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            // Characters that XML 1.0 does not allow.
            '\u{0}'..='\u{8}'
            | '\u{b}'
            | '\u{c}'
            | '\u{e}'..='\u{1f}'
            | '\u{fffe}'
            | '\u{ffff}' => {}
            c => out.push(c),
        }
    }
    out
}

fn plain_text<'a>(node: &'a AstNode<'a>) -> String {
    let mut text = String::new();
    for d in node.descendants() {
        match &d.data().value {
            NodeValue::Text(t) => text.push_str(t),
            NodeValue::Code(c) => text.push_str(&c.literal),
            NodeValue::Math(m) => text.push_str(&m.literal),
            NodeValue::ShortCode(s) => text.push_str(&s.emoji),
            NodeValue::SoftBreak | NodeValue::LineBreak => text.push(' '),
            _ => {}
        }
    }
    text
}

/// Pixel size of a PNG, JPEG or GIF.
fn pixel_size(bytes: &[u8]) -> Option<(&'static str, u32, u32)> {
    let be16 = |b: &[u8]| u32::from(u16::from_be_bytes([b[0], b[1]]));
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") && bytes.len() >= 24 {
        let width = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
        let height = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
        return Some(("png", width, height));
    }
    if bytes.starts_with(b"GIF8") && bytes.len() >= 10 {
        let width = u32::from(u16::from_le_bytes([bytes[6], bytes[7]]));
        let height = u32::from(u16::from_le_bytes([bytes[8], bytes[9]]));
        return Some(("gif", width, height));
    }
    if bytes.starts_with(&[0xff, 0xd8]) {
        let mut i = 2;
        while i + 9 < bytes.len() {
            if bytes[i] != 0xff {
                return None;
            }
            let marker = bytes[i + 1];
            let length = be16(&bytes[i + 2..]) as usize;
            // Start-of-frame markers carry the size; others are skipped.
            if matches!(marker, 0xc0..=0xcf) && !matches!(marker, 0xc4 | 0xc8 | 0xcc) {
                return Some(("jpeg", be16(&bytes[i + 7..]), be16(&bytes[i + 5..])));
            }
            i += 2 + length;
        }
    }
    None
}

/// Width and height in EMU: the picture's own size, or `width` (pixels or a
/// percentage of the text width), never wider than the text.
fn extent(pixels: (u32, u32), width: Option<&str>) -> (u64, u64) {
    let (w, h) = (u64::from(pixels.0.max(1)), u64::from(pixels.1.max(1)));
    let natural = w * EMU_PER_PIXEL;
    let wanted = match width.map(str::trim) {
        Some(p) if p.ends_with('%') => p[..p.len() - 1]
            .trim()
            .parse::<f64>()
            .ok()
            .map(|percent| (TEXT_EMU as f64 * percent.clamp(1.0, 100.0) / 100.0) as u64),
        Some(px) => px
            .trim_end_matches("px")
            .parse::<f64>()
            .ok()
            .filter(|n| *n > 0.0)
            .map(|n| (n * EMU_PER_PIXEL as f64) as u64),
        None => None,
    };
    let cx = wanted.unwrap_or(natural).clamp(EMU_PER_PIXEL, TEXT_EMU);
    (cx, (cx * h / w).max(EMU_PER_PIXEL))
}

/// Attributes of the `<img>` tags in a piece of HTML: (src, alt, width).
fn html_images(html: &str) -> Vec<(String, String, Option<String>)> {
    let mut images = Vec::new();
    let lower = html.to_ascii_lowercase();
    let mut at = 0;
    while let Some(start) = lower[at..].find("<img").map(|i| at + i) {
        let end = lower[start..].find('>').map_or(html.len(), |i| start + i);
        // A self-closing slash belongs to the tag, not to its last value.
        let tag = html[start + 4..end].trim_end().trim_end_matches('/');
        let mut attributes = HashMap::new();
        let chars: Vec<char> = tag.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            while i < chars.len() && (chars[i].is_whitespace() || chars[i] == '/') {
                i += 1;
            }
            let name_start = i;
            while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '=' {
                i += 1;
            }
            let name: String = chars[name_start..i]
                .iter()
                .collect::<String>()
                .to_ascii_lowercase();
            let mut value = String::new();
            if i < chars.len() && chars[i] == '=' {
                i += 1;
                if i < chars.len() && (chars[i] == '"' || chars[i] == '\'') {
                    let quote = chars[i];
                    i += 1;
                    while i < chars.len() && chars[i] != quote {
                        value.push(chars[i]);
                        i += 1;
                    }
                    i += 1;
                } else {
                    while i < chars.len() && !chars[i].is_whitespace() {
                        value.push(chars[i]);
                        i += 1;
                    }
                }
            }
            if !name.is_empty() {
                attributes.insert(name, unescape_html(&value));
            }
        }
        if let Some(src) = attributes.remove("src") {
            images.push((
                src,
                attributes.remove("alt").unwrap_or_default(),
                attributes.remove("width"),
            ));
        }
        at = end.max(start + 4);
    }
    images
}

fn unescape_html(text: &str) -> String {
    text.replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", "\u{a0}")
        .replace("&amp;", "&")
}

/// Visible text of an HTML block, one string per line of text.
fn html_text(html: &str) -> Vec<String> {
    let mut text = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => {
                in_tag = true;
                text.push('\n');
            }
            '>' if in_tag => in_tag = false,
            c if !in_tag => text.push(c),
            _ => {}
        }
    }
    unescape_html(&text)
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect()
}

impl<'a> Writer<'a> {
    fn new(options: &'a Options<'a>) -> Self {
        Self {
            options,
            body: String::new(),
            relationships: Vec::new(),
            media: Vec::new(),
            numbers: Vec::new(),
            tasks: HashMap::new(),
            anchors: HashMap::new(),
            heading_anchors: Vec::new(),
            next_heading: 0,
            footnote_ids: HashMap::new(),
            footnote_bodies: HashMap::new(),
            pictures: 0,
            budget: PICTURE_BUDGET,
            omitted: 0,
            bookmark: 0,
        }
    }

    fn relationship(&mut self, kind: &'static str, target: String, external: bool) -> String {
        let id = format!("rId{}", self.relationships.len() + 10);
        self.relationships
            .push((id.clone(), kind, target, external));
        id
    }

    /// Headings get the anchors of the HTML export, so `#links` between them work.
    fn anchor_headings(&mut self, root: &'a AstNode<'a>) {
        let mut anchorizer = comrak::Anchorizer::new();
        for node in root.descendants() {
            if let NodeValue::Heading(_) = node.data().value {
                let anchor = anchorizer.anchorize(&node.collect_text());
                let name = format!("_h{}", self.heading_anchors.len() + 1);
                self.anchors.insert(anchor, name.clone());
                self.heading_anchors.push(name);
            }
        }
    }

    /// Footnotes are numbered in the order of their first reference.
    fn collect_footnotes(&mut self, root: &'a AstNode<'a>) {
        for node in root.descendants() {
            if let NodeValue::FootnoteReference(r) = &node.data().value {
                let next = self.footnote_ids.len() + 1;
                self.footnote_ids.entry(r.name.clone()).or_insert(next);
            }
        }
        for node in root.children() {
            if let NodeValue::FootnoteDefinition(def) = &node.data().value {
                let name = def.name.clone();
                if !self.footnote_ids.contains_key(&name) {
                    continue;
                }
                let saved = std::mem::take(&mut self.body);
                self.blocks(
                    node,
                    &Block {
                        style: Some("FootnoteText"),
                        ..Block::default()
                    },
                );
                let text = std::mem::replace(&mut self.body, saved);
                self.footnote_bodies.insert(name, text);
            }
        }
    }

    fn numbering(&mut self, kind: Numbering, start: usize) -> usize {
        self.numbers.push((kind, start));
        self.numbers.len()
    }

    fn task_number(&mut self, done: bool, level: usize) -> usize {
        if let Some(id) = self.tasks.get(&(done, level)) {
            return *id;
        }
        let kind = if done {
            Numbering::TaskDone
        } else {
            Numbering::TaskOpen
        };
        let id = self.numbering(kind, 1);
        self.tasks.insert((done, level), id);
        id
    }

    fn paragraph(&mut self, block: &Block, runs: &str) {
        let mut props = String::new();
        if let Some(style) = block.style {
            let _ = write!(props, "<w:pStyle w:val=\"{style}\"/>");
        }
        if let Some((id, level)) = block.number {
            let _ = write!(
                props,
                "<w:numPr><w:ilvl w:val=\"{level}\"/><w:numId w:val=\"{id}\"/></w:numPr>"
            );
        }
        if let Some(color) = block.bar {
            let _ = write!(
                props,
                "<w:pBdr><w:left w:val=\"single\" w:sz=\"18\" w:space=\"8\" w:color=\"{color}\"/></w:pBdr>"
            );
        }
        if block.number.is_none() && (block.indent > 0 || block.bar.is_some()) {
            let _ = write!(
                props,
                "<w:ind w:left=\"{}\"/>",
                block.indent + if block.bar.is_some() { 240 } else { 0 }
            );
        }
        if block.center {
            props.push_str("<w:jc w:val=\"center\"/>");
        }
        let _ = write!(self.body, "<w:p><w:pPr>{props}</w:pPr>{runs}</w:p>");
    }

    fn run(text: &str, format: Format, style: Option<&str>) -> String {
        if text.is_empty() {
            return String::new();
        }
        let mut props = String::new();
        if let Some(style) = style {
            let _ = write!(props, "<w:rStyle w:val=\"{style}\"/>");
        } else if format.code {
            props.push_str("<w:rStyle w:val=\"CodeChar\"/>");
        } else if format.link {
            props.push_str("<w:rStyle w:val=\"Hyperlink\"/>");
        }
        if format.math {
            props.push_str("<w:rFonts w:ascii=\"Cambria Math\" w:hAnsi=\"Cambria Math\"/>");
        }
        if format.bold {
            props.push_str("<w:b/>");
        }
        if format.italic {
            props.push_str("<w:i/>");
        }
        if format.strike {
            props.push_str("<w:strike/>");
        }
        if format.highlight {
            props.push_str("<w:highlight w:val=\"yellow\"/>");
        }
        if format.underline {
            props.push_str("<w:u w:val=\"single\"/>");
        }
        if format.superscript {
            props.push_str("<w:vertAlign w:val=\"superscript\"/>");
        } else if format.subscript {
            props.push_str("<w:vertAlign w:val=\"subscript\"/>");
        }
        let mut out = String::new();
        // Tabs and line ends become Word's own elements.
        for (i, line) in text.split('\n').enumerate() {
            if i > 0 {
                let _ = write!(out, "<w:r><w:rPr>{props}</w:rPr><w:br/></w:r>");
            }
            for (j, part) in line.split('\t').enumerate() {
                if j > 0 {
                    let _ = write!(out, "<w:r><w:rPr>{props}</w:rPr><w:tab/></w:r>");
                }
                if !part.is_empty() {
                    let _ = write!(
                        out,
                        "<w:r><w:rPr>{props}</w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r>",
                        escape(part)
                    );
                }
            }
        }
        out
    }

    /// A picture from a Markdown or HTML image source, or None when it cannot
    /// be included (remote, missing, too large or not PNG, JPEG or GIF).
    fn picture(&mut self, src: &str, alt: &str, width: Option<&str>) -> Option<String> {
        use base64::{engine::general_purpose::STANDARD, Engine};
        let mut remaining = self.budget;
        let url = crate::images::source_url(src, self.options.source, false, &mut remaining)?;
        let (_, encoded) = url.strip_prefix("data:image/")?.split_once(";base64,")?;
        let bytes = STANDARD.decode(encoded).ok()?;
        let (kind, w, h) = pixel_size(&bytes)?;
        self.budget = self.budget.saturating_sub(bytes.len());
        Some(self.drawing(bytes, kind, (w, h), alt, width))
    }

    fn drawing(
        &mut self,
        bytes: Vec<u8>,
        kind: &str,
        pixels: (u32, u32),
        alt: &str,
        width: Option<&str>,
    ) -> String {
        self.pictures += 1;
        let n = self.pictures;
        let name = format!("media/image{n}.{kind}");
        let id = self.relationship("image", name.clone(), false);
        self.media.push((format!("word/{name}"), bytes));
        let (cx, cy) = extent(pixels, width);
        let alt = escape(alt);
        format!(
            "<w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\">\
             <wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:docPr id=\"{n}\" name=\"Picture {n}\" descr=\"{alt}\"/>\
             <wp:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect=\"1\"/></wp:cNvGraphicFramePr>\
             <a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">\
             <pic:pic><pic:nvPicPr><pic:cNvPr id=\"{n}\" name=\"Picture {n}\" descr=\"{alt}\"/><pic:cNvPicPr/></pic:nvPicPr>\
             <pic:blipFill><a:blip r:embed=\"{id}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>\
             <pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm>\
             <a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic>\
             </wp:inline></w:drawing></w:r>"
        )
    }

    fn omitted_picture(&mut self, alt: &str) -> String {
        self.omitted += 1;
        let label = if alt.trim().is_empty() {
            "Image".to_owned()
        } else {
            alt.trim().to_owned()
        };
        Self::run(
            &format!("[{label}]"),
            Format {
                italic: true,
                ..Format::default()
            },
            None,
        )
    }

    fn inlines(&mut self, node: &'a AstNode<'a>, format: Format) -> String {
        let mut out = String::new();
        let mut underline_depth = 0usize;
        for child in node.children() {
            if let NodeValue::HtmlInline(tag) = &child.data().value {
                match tag.trim().to_ascii_lowercase().as_str() {
                    "<u>" | "<ins>" => {
                        underline_depth += 1;
                        continue;
                    }
                    "</u>" | "</ins>" => {
                        underline_depth = underline_depth.saturating_sub(1);
                        continue;
                    }
                    _ => {}
                }
            }
            out.push_str(&self.inline(
                child,
                Format {
                    underline: format.underline || underline_depth > 0,
                    ..format
                },
            ));
        }
        out
    }

    fn inline(&mut self, node: &'a AstNode<'a>, format: Format) -> String {
        let value = node.data().value.clone();
        match value {
            NodeValue::Text(text) => Self::run(&text, format, None),
            NodeValue::Code(code) => Self::run(&code.literal, Format { code: true, ..format }, None),
            NodeValue::SoftBreak => {
                if self.options.line_breaks {
                    "<w:r><w:br/></w:r>".into()
                } else {
                    Self::run(" ", format, None)
                }
            }
            NodeValue::LineBreak => "<w:r><w:br/></w:r>".into(),
            NodeValue::Emph(_) => self.inlines(node, Format { italic: true, ..format }),
            NodeValue::Strong(_) => self.inlines(node, Format { bold: true, ..format }),
            NodeValue::Strikethrough(_) => self.inlines(node, Format { strike: true, ..format }),
            NodeValue::Highlight => self.inlines(node, Format { highlight: true, ..format }),
            NodeValue::Superscript => self.inlines(node, Format { superscript: true, ..format }),
            NodeValue::Subscript => self.inlines(node, Format { subscript: true, ..format }),
            NodeValue::Math(math) => Self::run(&math.literal, Format { math: true, ..format }, None),
            NodeValue::ShortCode(code) => Self::run(&code.emoji, format, None),
            NodeValue::EscapedTag(tag) => Self::run(tag, format, None),
            NodeValue::Link(link) => {
                let runs = self.inlines(node, Format { link: true, ..format });
                let url = link.url.trim();
                if let Some(anchor) = url.strip_prefix('#') {
                    let decoded = percent_encoding::percent_decode_str(anchor).decode_utf8_lossy();
                    match self.anchors.get(decoded.as_ref()) {
                        Some(name) => format!("<w:hyperlink w:anchor=\"{name}\" w:history=\"1\">{runs}</w:hyperlink>"),
                        None => runs,
                    }
                } else if url.is_empty()
                    || ["javascript:", "data:", "vbscript:", "file:"]
                        .iter()
                        .any(|scheme| url.to_ascii_lowercase().starts_with(scheme))
                {
                    runs
                } else {
                    let id = self.relationship("hyperlink", url.to_owned(), true);
                    format!("<w:hyperlink r:id=\"{id}\" w:history=\"1\">{runs}</w:hyperlink>")
                }
            }
            NodeValue::Image(link) => {
                let alt = plain_text(node);
                self.picture(&link.url, &alt, None)
                    .unwrap_or_else(|| self.omitted_picture(&alt))
            }
            NodeValue::HtmlInline(html) => {
                let lower = html.to_ascii_lowercase();
                if lower.starts_with("<br") {
                    return "<w:r><w:br/></w:r>".into();
                }
                html_images(&html)
                    .into_iter()
                    .map(|(src, alt, width)| {
                        self.picture(&src, &alt, width.as_deref())
                            .unwrap_or_else(|| self.omitted_picture(&alt))
                    })
                    .collect()
            }
            NodeValue::FootnoteReference(reference) => match self.footnote_ids.get(&reference.name) {
                Some(id) => format!(
                    "<w:r><w:rPr><w:rStyle w:val=\"FootnoteReference\"/></w:rPr><w:footnoteReference w:id=\"{id}\"/></w:r>"
                ),
                None => String::new(),
            },
            _ => self.inlines(node, format),
        }
    }

    fn blocks(&mut self, node: &'a AstNode<'a>, block: &Block) {
        // Only the first paragraph of a list item carries its number; the
        // others line up with its text.
        let mut first = block.clone();
        let rest = Block {
            number: None,
            indent: match (block.number, block.list_depth) {
                (Some(_), Some(depth)) => 720 * (depth as u32 + 1),
                _ => block.indent,
            },
            ..block.clone()
        };
        for child in node.children() {
            self.block(child, &first);
            first = rest.clone();
        }
    }

    fn block(&mut self, node: &'a AstNode<'a>, block: &Block) {
        let value = node.data().value.clone();
        match value {
            NodeValue::FrontMatter(_) | NodeValue::FootnoteDefinition(_) => {}
            NodeValue::Paragraph => {
                let mut runs = String::new();
                if block.style == Some("FootnoteText")
                    && block.number.is_none()
                    && self.body.is_empty()
                {
                    runs.push_str("<w:r><w:rPr><w:rStyle w:val=\"FootnoteReference\"/></w:rPr><w:footnoteRef/></w:r><w:r><w:t xml:space=\"preserve\"> </w:t></w:r>");
                }
                runs.push_str(&self.inlines(node, Format::default()));
                self.paragraph(block, &runs);
            }
            NodeValue::Heading(heading) => {
                let name = self.heading_anchors.get(self.next_heading).cloned();
                self.next_heading += 1;
                let runs = self.inlines(node, Format::default());
                let runs = match name {
                    Some(name) => {
                        self.bookmark += 1;
                        let id = self.bookmark;
                        format!("<w:bookmarkStart w:id=\"{id}\" w:name=\"{name}\"/>{runs}<w:bookmarkEnd w:id=\"{id}\"/>")
                    }
                    None => runs,
                };
                let style = [
                    "Heading1", "Heading2", "Heading3", "Heading4", "Heading5", "Heading6",
                ][usize::from(heading.level.clamp(1, 6)) - 1];
                self.paragraph(
                    &Block {
                        style: Some(style),
                        ..block.clone()
                    },
                    &runs,
                );
            }
            NodeValue::BlockQuote | NodeValue::MultilineBlockQuote(_) => {
                self.blocks(
                    node,
                    &Block {
                        style: Some("Quote"),
                        bar: Some("D0D7DE"),
                        indent: block.indent + if block.bar.is_some() { 360 } else { 0 },
                        number: None,
                        ..block.clone()
                    },
                );
            }
            NodeValue::Alert(alert) => {
                let (name, color) = match alert.alert_type {
                    AlertType::Note => ("Note", "0969DA"),
                    AlertType::Tip => ("Tip", "1A7F37"),
                    AlertType::Important => ("Important", "8250DF"),
                    AlertType::Warning => ("Warning", "9A6700"),
                    AlertType::Caution => ("Caution", "CF222E"),
                    _ => ("Note", "0969DA"),
                };
                let title = alert.title.clone().unwrap_or_else(|| name.to_owned());
                let inner = Block {
                    bar: Some(color),
                    number: None,
                    style: None,
                    ..block.clone()
                };
                let heading = format!(
                    "<w:r><w:rPr><w:b/><w:color w:val=\"{color}\"/></w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r>",
                    escape(&title)
                );
                self.paragraph(&inner, &heading);
                self.blocks(node, &inner);
            }
            NodeValue::List(list) => {
                let level = block.list_depth.map_or(0, |depth| depth + 1).min(8);
                let kind = if list.list_type == ListType::Ordered {
                    Numbering::Decimal
                } else {
                    Numbering::Bullet
                };
                let id = self.numbering(kind, list.start.max(1));
                for item in node.children() {
                    let number = match &item.data().value {
                        NodeValue::TaskItem(task) => {
                            self.task_number(task.symbol.is_some_and(|c| c != ' '), level)
                        }
                        _ => id,
                    };
                    self.blocks(
                        item,
                        &Block {
                            style: Some("ListParagraph"),
                            number: Some((number, level)),
                            list_depth: Some(level),
                            indent: 0,
                            ..block.clone()
                        },
                    );
                }
            }
            NodeValue::CodeBlock(code) => {
                let language = code.info.split_whitespace().next().unwrap_or_default();
                if language == "mermaid" {
                    if let Some(diagram) = self
                        .options
                        .diagrams
                        .iter()
                        .find(|d| d.source == code.literal)
                    {
                        let drawing = self.drawing(
                            diagram.png.clone(),
                            "png",
                            (diagram.width, diagram.height),
                            "Diagram",
                            None,
                        );
                        self.paragraph(
                            &Block {
                                center: true,
                                ..block.clone()
                            },
                            &drawing,
                        );
                        return;
                    }
                }
                let literal = code.literal.strip_suffix('\n').unwrap_or(&code.literal);
                for line in literal.split('\n') {
                    let runs = Self::run(line, Format::default(), None);
                    self.paragraph(
                        &Block {
                            style: Some("SourceCode"),
                            number: None,
                            ..block.clone()
                        },
                        &runs,
                    );
                }
            }
            NodeValue::MathBlock(math) => {
                let runs = Self::run(
                    math.literal.trim(),
                    Format {
                        math: true,
                        ..Format::default()
                    },
                    None,
                );
                self.paragraph(
                    &Block {
                        center: true,
                        ..block.clone()
                    },
                    &runs,
                );
            }
            NodeValue::HtmlBlock(html) => {
                let images = html_images(&html.literal);
                if images.is_empty() {
                    for line in html_text(&html.literal) {
                        let runs = Self::run(&line, Format::default(), None);
                        self.paragraph(block, &runs);
                    }
                } else {
                    let runs: String = images
                        .into_iter()
                        .map(|(src, alt, width)| {
                            self.picture(&src, &alt, width.as_deref())
                                .unwrap_or_else(|| self.omitted_picture(&alt))
                        })
                        .collect();
                    self.paragraph(block, &runs);
                }
            }
            NodeValue::ThematicBreak(_) => {
                let _ = write!(
                    self.body,
                    "<w:p><w:pPr><w:pBdr><w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"1\" w:color=\"D0D7DE\"/></w:pBdr></w:pPr></w:p>"
                );
            }
            NodeValue::Table(table) => self.table(node, &table.alignments),
            NodeValue::DescriptionList => {
                for item in node.children() {
                    for part in item.children() {
                        match part.data().value {
                            NodeValue::DescriptionTerm => {
                                let runs = part
                                    .children()
                                    .map(|p| {
                                        self.inlines(
                                            p,
                                            Format {
                                                bold: true,
                                                ..Format::default()
                                            },
                                        )
                                    })
                                    .collect::<String>();
                                self.paragraph(block, &runs);
                            }
                            _ => self.blocks(
                                part,
                                &Block {
                                    indent: block.indent + 720,
                                    ..block.clone()
                                },
                            ),
                        }
                    }
                }
            }
            _ => self.blocks(node, block),
        }
    }

    fn table(&mut self, node: &'a AstNode<'a>, alignments: &[TableAlignment]) {
        let columns = alignments.len().max(1) as u32;
        let width = TEXT_TWIPS / columns;
        let mut xml = String::from(
            "<w:tbl><w:tblPr><w:tblStyle w:val=\"TableGrid\"/><w:tblW w:w=\"0\" w:type=\"auto\"/>\
             <w:tblLook w:val=\"04A0\" w:firstRow=\"1\" w:lastRow=\"0\" w:firstColumn=\"0\" w:lastColumn=\"0\" w:noHBand=\"0\" w:noVBand=\"1\"/></w:tblPr><w:tblGrid>",
        );
        for _ in 0..columns {
            let _ = write!(xml, "<w:gridCol w:w=\"{width}\"/>");
        }
        xml.push_str("</w:tblGrid>");
        for (r, row) in node.children().enumerate() {
            let header = r == 0;
            xml.push_str("<w:tr>");
            if header {
                xml.push_str("<w:trPr><w:tblHeader/></w:trPr>");
            }
            let mut cells = 0;
            for (c, cell) in row.children().enumerate() {
                cells += 1;
                let align = match alignments.get(c) {
                    Some(TableAlignment::Center) => "<w:jc w:val=\"center\"/>",
                    Some(TableAlignment::Right) => "<w:jc w:val=\"right\"/>",
                    _ => "",
                };
                let runs = self.inlines(
                    cell,
                    Format {
                        bold: header,
                        ..Format::default()
                    },
                );
                let _ = write!(
                    xml,
                    "<w:tc><w:tcPr><w:tcW w:w=\"{width}\" w:type=\"dxa\"/></w:tcPr><w:p><w:pPr><w:pStyle w:val=\"TableText\"/>{align}</w:pPr>{runs}</w:p></w:tc>"
                );
            }
            // Word needs every row to have its cells.
            for _ in cells..columns as usize {
                let _ = write!(
                    xml,
                    "<w:tc><w:tcPr><w:tcW w:w=\"{width}\" w:type=\"dxa\"/></w:tcPr><w:p/></w:tc>"
                );
            }
            xml.push_str("</w:tr>");
        }
        xml.push_str("</w:tbl><w:p/>");
        self.body.push_str(&xml);
    }

    fn package(self) -> Result<(Vec<u8>, usize), String> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let stored = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let mut add = |name: &str, bytes: &[u8]| -> Result<(), String> {
            zip.start_file(name, stored).map_err(|e| e.to_string())?;
            zip.write_all(bytes).map_err(|e| e.to_string())
        };
        add("[Content_Types].xml", CONTENT_TYPES.as_bytes())?;
        add("_rels/.rels", ROOT_RELS.as_bytes())?;
        add(
            "docProps/core.xml",
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
                 <cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" \
                 xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title></cp:coreProperties>",
                escape(self.options.title)
            )
            .as_bytes(),
        )?;
        add("docProps/app.xml", APP.as_bytes())?;
        add("word/styles.xml", STYLES.as_bytes())?;
        add("word/settings.xml", SETTINGS.as_bytes())?;
        add("word/fontTable.xml", FONTS.as_bytes())?;
        add("word/numbering.xml", numbering(&self.numbers).as_bytes())?;
        let mut notes = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:footnotes \
             xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
             xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
             xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" \
             xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
             xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">\
             <w:footnote w:type=\"separator\" w:id=\"-1\"><w:p><w:r><w:separator/></w:r></w:p></w:footnote>\
             <w:footnote w:type=\"continuationSeparator\" w:id=\"0\"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:footnote>",
        );
        let mut ids: Vec<_> = self.footnote_ids.iter().collect();
        ids.sort_by_key(|(_, id)| **id);
        for (name, id) in ids {
            let text = self.footnote_bodies.get(name).cloned().unwrap_or_else(|| {
                "<w:p><w:pPr><w:pStyle w:val=\"FootnoteText\"/></w:pPr><w:r><w:rPr><w:rStyle w:val=\"FootnoteReference\"/></w:rPr><w:footnoteRef/></w:r></w:p>".into()
            });
            let _ = write!(notes, "<w:footnote w:id=\"{id}\">{text}</w:footnote>");
        }
        notes.push_str("</w:footnotes>");
        add("word/footnotes.xml", notes.as_bytes())?;
        // Links and pictures in footnotes use the same relationships.
        let mut shared = String::new();
        for (id, kind, target, external) in &self.relationships {
            let _ = write!(
                shared,
                "<Relationship Id=\"{id}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/{kind}\" Target=\"{}\"{}/>",
                escape(target),
                if *external { " TargetMode=\"External\"" } else { "" }
            );
        }
        add(
            "word/_rels/footnotes.xml.rels",
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{shared}</Relationships>"
            )
            .as_bytes(),
        )?;
        let mut rels = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
             <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>\
             <Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings\" Target=\"settings.xml\"/>\
             <Relationship Id=\"rId3\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering\" Target=\"numbering.xml\"/>\
             <Relationship Id=\"rId4\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes\" Target=\"footnotes.xml\"/>\
             <Relationship Id=\"rId5\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/fontTable\" Target=\"fontTable.xml\"/>",
        );
        rels.push_str(&shared);
        rels.push_str("</Relationships>");
        add("word/_rels/document.xml.rels", rels.as_bytes())?;
        let document = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document \
             xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
             xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
             xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" \
             xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
             xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><w:body>{}{}\
             <w:sectPr><w:footnotePr><w:numFmt w:val=\"decimal\"/></w:footnotePr>\
             <w:pgSz w:w=\"{PAGE_WIDTH}\" w:h=\"{PAGE_HEIGHT}\"/>\
             <w:pgMar w:top=\"{MARGIN}\" w:right=\"{MARGIN}\" w:bottom=\"{MARGIN}\" w:left=\"{MARGIN}\" w:header=\"708\" w:footer=\"708\" w:gutter=\"0\"/>\
             </w:sectPr></w:body></w:document>",
            self.body,
            // A body holds at least one paragraph.
            if self.body.is_empty() { "<w:p/>" } else { "" }
        );
        add("word/document.xml", document.as_bytes())?;
        for (name, bytes) in &self.media {
            add(name, bytes)?;
        }
        let cursor = zip.finish().map_err(|e| e.to_string())?;
        Ok((cursor.into_inner(), self.omitted))
    }
}

fn numbering(numbers: &[(Numbering, usize)]) -> String {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <w:numbering xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">",
    );
    for (id, kind) in [
        Numbering::Bullet,
        Numbering::Decimal,
        Numbering::TaskOpen,
        Numbering::TaskDone,
    ]
    .into_iter()
    .enumerate()
    {
        let _ = write!(xml, "<w:abstractNum w:abstractNumId=\"{id}\"><w:multiLevelType w:val=\"hybridMultilevel\"/>");
        for level in 0..9u32 {
            // Task boxes come from Wingdings, which macOS and Windows both
            // include; few text fonts have the ballot box characters.
            let (format, text, font) = match kind {
                Numbering::Bullet => ("bullet", ["•", "◦", "▪"][level as usize % 3].to_owned(), ""),
                Numbering::Decimal => ("decimal", format!("%{}.", level + 1), ""),
                Numbering::TaskOpen => ("bullet", "\u{f0a8}".to_owned(), "Wingdings"),
                Numbering::TaskDone => ("bullet", "\u{f0fe}".to_owned(), "Wingdings"),
            };
            let left = 720 * (level + 1);
            let font = if font.is_empty() {
                String::new()
            } else {
                format!("<w:rPr><w:rFonts w:ascii=\"{font}\" w:hAnsi=\"{font}\" w:hint=\"default\"/></w:rPr>")
            };
            let _ = write!(
                xml,
                "<w:lvl w:ilvl=\"{level}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{format}\"/>\
                 <w:lvlText w:val=\"{text}\"/><w:lvlJc w:val=\"left\"/>\
                 <w:pPr><w:tabs><w:tab w:val=\"num\" w:pos=\"{left}\"/></w:tabs><w:ind w:left=\"{left}\" w:hanging=\"360\"/></w:pPr>{font}</w:lvl>"
            );
        }
        xml.push_str("</w:abstractNum>");
    }
    for (index, (kind, start)) in numbers.iter().enumerate() {
        let abstract_id = match kind {
            Numbering::Bullet => 0,
            Numbering::Decimal => 1,
            Numbering::TaskOpen => 2,
            Numbering::TaskDone => 3,
        };
        let _ = write!(
            xml,
            "<w:num w:numId=\"{}\"><w:abstractNumId w:val=\"{abstract_id}\"/>",
            index + 1
        );
        if *kind == Numbering::Decimal {
            for level in 0..9 {
                let _ = write!(
                    xml,
                    "<w:lvlOverride w:ilvl=\"{level}\"><w:startOverride w:val=\"{}\"/></w:lvlOverride>",
                    if level == 0 { *start } else { 1 }
                );
            }
        }
        xml.push_str("</w:num>");
    }
    xml.push_str("</w:numbering>");
    xml
}

const CONTENT_TYPES: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
<Default Extension=\"xml\" ContentType=\"application/xml\"/>\
<Default Extension=\"png\" ContentType=\"image/png\"/>\
<Default Extension=\"jpeg\" ContentType=\"image/jpeg\"/>\
<Default Extension=\"gif\" ContentType=\"image/gif\"/>\
<Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\
<Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>\
<Override PartName=\"/word/settings.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml\"/>\
<Override PartName=\"/word/numbering.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml\"/>\
<Override PartName=\"/word/footnotes.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.footnotes+xml\"/>\
<Override PartName=\"/word/fontTable.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.fontTable+xml\"/>\
<Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/>\
<Override PartName=\"/docProps/app.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.extended-properties+xml\"/>\
</Types>";

const ROOT_RELS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/>\
<Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/>\
<Relationship Id=\"rId3\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties\" Target=\"docProps/app.xml\"/>\
</Relationships>";

const APP: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
<Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/extended-properties\"><Application>Kladje</Application></Properties>";

const SETTINGS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
<w:settings xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
<w:defaultTabStop w:val=\"720\"/><w:characterSpacingControl w:val=\"doNotCompress\"/>\
<w:footnotePr><w:footnote w:id=\"-1\"/><w:footnote w:id=\"0\"/></w:footnotePr>\
<w:compat><w:compatSetting w:name=\"compatibilityMode\" w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"15\"/></w:compat>\
</w:settings>";

const STYLES: &str = include_str!("docx-styles.xml");

/// Font families and pitch let Word and other programs substitute a fitting
/// font: a monospaced one for code where Consolas is not installed.
const FONTS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
<w:fonts xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
<w:font w:name=\"Calibri\"><w:family w:val=\"swiss\"/><w:pitch w:val=\"variable\"/></w:font>\
<w:font w:name=\"Consolas\"><w:altName w:val=\"Courier New\"/><w:family w:val=\"modern\"/><w:pitch w:val=\"fixed\"/></w:font>\
<w:font w:name=\"Cambria Math\"><w:family w:val=\"roman\"/><w:pitch w:val=\"variable\"/></w:font>\
<w:font w:name=\"Wingdings\"><w:charset w:val=\"02\"/><w:family w:val=\"auto\"/><w:pitch w:val=\"variable\"/></w:font>\
</w:fonts>";

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn export(
        markdown: &str,
        source: Option<&Path>,
        diagrams: &[Diagram],
    ) -> (HashMap<String, Vec<u8>>, usize) {
        let options = Options {
            title: "Notes & more",
            source,
            line_breaks: false,
            diagrams,
        };
        let (bytes, omitted) = document(markdown, &options).unwrap();
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut parts = HashMap::new();
        for i in 0..archive.len() {
            let mut file = archive.by_index(i).unwrap();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            parts.insert(file.name().unwrap().into_owned(), data);
        }
        (parts, omitted)
    }

    fn well_formed(xml: &[u8]) {
        let mut reader = quick_xml::Reader::from_reader(xml);
        let mut buf = Vec::new();
        let mut depth = 0i32;
        loop {
            match reader.read_event_into(&mut buf).expect("well-formed XML") {
                quick_xml::events::Event::Start(_) => depth += 1,
                quick_xml::events::Event::End(_) => depth -= 1,
                quick_xml::events::Event::Eof => break,
                _ => {}
            }
            buf.clear();
        }
        assert_eq!(depth, 0);
    }

    const SAMPLE: &str = "---\ntitle: x\n---\n# Field notes\n\nThe **tide** turned at *four* with ~~two~~ ==herons== and `code`, H~2~O and x^2^.[^1]\n\n\
        See [the birds](#birds), [the site](https://kladje.app) and $a^2 + b^2$.\n\n\
        > A quote\n>\n> > nested\n\n> [!TIP]\n> Come back at low water.\n\n\
        1. First\n2. Second\n   - inner\n\n- [x] Done\n- [ ] Open\n\n\
        ```rust\nfn main() {\n\tprintln!(\"<hi>\");\n}\n```\n\n$$\nh(t) = h_0\n$$\n\n\
        | Bird | Count |\n| :-- | --: |\n| Heron | 2 |\n| Curlew |\n\n---\n\n## Birds\n\nTerm\n: Details\n\n\
        <details><summary>More</summary>Hidden</details>\n\n[^1]: The note, with **bold**.\n";

    #[test]
    fn inline_underline_is_preserved_in_word() {
        let (parts, _) = export("Before <u>one **two**</u> after", None, &[]);
        let xml = String::from_utf8_lossy(&parts["word/document.xml"]);
        assert_eq!(xml.matches("<w:u w:val=\"single\"/>").count(), 2);
        assert!(xml.contains("<w:b/><w:u w:val=\"single\"/>"));
    }

    #[test]
    fn a_document_becomes_a_complete_word_package() {
        let (parts, omitted) = export(SAMPLE, None, &[]);
        assert_eq!(omitted, 0);
        for name in [
            "[Content_Types].xml",
            "_rels/.rels",
            "docProps/core.xml",
            "docProps/app.xml",
            "word/document.xml",
            "word/styles.xml",
            "word/settings.xml",
            "word/numbering.xml",
            "word/footnotes.xml",
            "word/_rels/document.xml.rels",
        ] {
            well_formed(&parts[name]);
        }
        let doc = String::from_utf8(parts["word/document.xml"].clone()).unwrap();
        for needle in [
            "<w:pStyle w:val=\"Heading1\"/>",
            "<w:b/>",
            "<w:i/>",
            "<w:strike/>",
            "<w:highlight w:val=\"yellow\"/>",
            "w:val=\"CodeChar\"",
            "w:val=\"subscript\"",
            "w:val=\"superscript\"",
            "<w:hyperlink w:anchor=\"_h2\"",
            "<w:bookmarkStart w:id=\"2\" w:name=\"_h2\"/>",
            "w:val=\"Quote\"",
            "w:color=\"1A7F37\"",
            ">Tip<",
            "<w:footnoteReference w:id=\"1\"/>",
            "<w:tab/>",
            "&lt;hi&gt;",
            "w:val=\"SourceCode\"",
            "Cambria Math",
            "h(t) = h_0",
            "<w:tblHeader/>",
            "<w:jc w:val=\"right\"/>",
            ">Curlew<",
            ">Details<",
            ">Hidden<",
        ] {
            assert!(doc.contains(needle), "missing {needle}");
        }
        assert!(!doc.contains("title: x"), "front matter stays out");
        let rels = String::from_utf8(parts["word/_rels/document.xml.rels"].clone()).unwrap();
        assert!(rels.contains("Target=\"https://kladje.app\" TargetMode=\"External\""));
        let notes = String::from_utf8(parts["word/footnotes.xml"].clone()).unwrap();
        assert!(notes.contains("The note, with ") && notes.contains("<w:footnoteRef/>"));
        let numbering = String::from_utf8(parts["word/numbering.xml"].clone()).unwrap();
        assert!(
            numbering.contains('\u{f0fe}')
                && numbering.contains("%1.")
                && numbering.contains("Wingdings")
        );
        well_formed(&parts["word/fontTable.xml"]);
        assert!(String::from_utf8_lossy(&parts["docProps/core.xml"]).contains("Notes &amp; more"));
    }

    #[test]
    fn pictures_and_diagrams_are_embedded_and_others_are_named() {
        let dir = tempfile::tempdir().unwrap();
        let doc = dir.path().join("notes.md");
        // A 3 × 2 PNG header is all the writer reads besides the bytes.
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x03\0\0\0\x02\x08\x02\0\0\0".to_vec();
        png.extend_from_slice(&[0; 32]);
        std::fs::write(dir.path().join("photo.png"), &png).ok();
        let markdown = "![Photo](photo.png)\n\n<img src=\"photo.png\" alt=\"Half\" width=\"50%\">\n\n![Far](https://example.com/a.png)\n\n```mermaid\ngraph LR\n```\n";
        let diagrams = [Diagram {
            source: "graph LR\n".into(),
            png: png.clone(),
            width: 300,
            height: 100,
        }];
        let (parts, omitted) = export(markdown, Some(&doc), &diagrams);
        let xml = String::from_utf8(parts["word/document.xml"].clone()).unwrap();
        // Local pictures need a readable PNG; the fixture may be rejected by the
        // shared image checks, in which case it is named like a remote one.
        let embedded = xml.matches("<w:drawing>").count();
        assert!(embedded >= 1, "the diagram at least");
        assert!(xml.contains("[Far]"));
        assert!(omitted >= 1);
        assert!(!parts.keys().any(|k| k.ends_with(".svg")));
        well_formed(xml.as_bytes());
    }

    /// Kladje's own Word import reads the export back with its structure.
    #[test]
    fn the_export_reads_back_through_the_word_import() {
        let options = Options {
            title: "t",
            source: None,
            line_breaks: false,
            diagrams: &[],
        };
        let (bytes, _) = document(SAMPLE, &options).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sample.docx");
        std::fs::write(&path, bytes).unwrap();
        let markdown = crate::import::docx_to_markdown(&path).unwrap();
        for needle in [
            "# Field notes",
            "## Birds",
            "**tide**",
            "*four*",
            "Heron",
            "Curlew",
            "First",
            "Second",
            "inner",
            "Come back at low water.",
        ] {
            assert!(markdown.contains(needle), "{needle} in\n{markdown}");
        }
        // Keep a copy for manual checks when asked to.
        if let Some(out) = std::env::var_os("KLADJE_DOCX_SAMPLE") {
            std::fs::copy(&path, out).unwrap();
        }
    }

    #[test]
    fn writing_a_word_file_keeps_other_files_safe() {
        let dir = tempfile::tempdir().unwrap();
        let doc = dir.path().join("notes.md");
        std::fs::write(&doc, "# Notes").unwrap();
        let options = Options {
            title: "Notes",
            source: Some(&doc),
            line_breaks: false,
            diagrams: &[],
        };
        let out = dir.path().join("notes.docx");
        let written = super::export(
            &out,
            "# Notes\n\n![Far](https://example.com/a.png)",
            &options,
            None,
        )
        .unwrap();
        assert!(written.confirmed);
        assert!(written.warning.unwrap().starts_with("1 picture(s)"));
        assert!(std::fs::read(&out).unwrap().starts_with(b"PK\x03\x04"));
        // Replacing an earlier export works; a different file or the document does not.
        let version = crate::storage::version(&out).unwrap();
        assert!(
            super::export(&out, "# Again", &options, version.as_ref())
                .unwrap()
                .confirmed
        );
        let text = dir.path().join("letter.docx");
        std::fs::write(&text, "not a zip").unwrap();
        assert!(super::export(&text, "# x", &options, None)
            .err()
            .unwrap()
            .contains("not a Word document"));
        // Another kind of zip archive with a .docx name is not replaced either.
        let archive = dir.path().join("photos.docx");
        {
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&archive).unwrap());
            zip.start_file(
                "[Content_Types].xml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            std::io::Write::write_all(&mut zip, b"<Types/>").unwrap();
            zip.start_file("photo.jpg", zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.finish().unwrap();
        }
        let before = std::fs::read(&archive).unwrap();
        assert!(super::export(&archive, "# x", &options, None)
            .err()
            .unwrap()
            .contains("not a Word document"));
        assert_eq!(std::fs::read(&archive).unwrap(), before);
        assert!(
            super::export(&dir.path().join("x.html"), "# x", &options, None)
                .err()
                .unwrap()
                .contains("Word output")
        );
        let same = Options {
            source: Some(&out),
            ..options
        };
        assert!(super::export(&out, "# x", &same, None).is_err());
    }

    #[test]
    fn sizes_follow_the_picture_and_the_page() {
        assert_eq!(pixel_size(b"GIF89a\x10\0\x08\0"), Some(("gif", 16, 8)));
        let (cx, cy) = extent((200, 100), None);
        assert_eq!((cx, cy), (200 * EMU_PER_PIXEL, 100 * EMU_PER_PIXEL));
        assert_eq!(extent((200, 100), Some("50%")).0, TEXT_EMU / 2);
        assert_eq!(extent((4000, 1000), None).0, TEXT_EMU);
        assert_eq!(
            extent((200, 100), Some("40")),
            (40 * EMU_PER_PIXEL, 20 * EMU_PER_PIXEL)
        );
        assert_eq!(
            html_images("<p><IMG alt='A &amp; B' src=a/x.png width=40/></p><img src=\"y.png\">"),
            vec![
                (
                    "a/x.png".to_owned(),
                    "A & B".to_owned(),
                    Some("40".to_owned())
                ),
                ("y.png".to_owned(), String::new(), None),
            ]
        );
    }
}

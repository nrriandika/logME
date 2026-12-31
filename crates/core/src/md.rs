//! A line-level view of a Markdown file. Lines keep their own terminators, so any line
//! that is not deliberately changed is written back byte for byte.

use std::ops::Range;

pub const BEGIN: &str = "<!-- logme:begin ";
pub const END: &str = "<!-- logme:end ";

pub struct Doc {
    pub lines: Vec<String>,
    eol: &'static str,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Heading {
    pub line: usize,
    pub level: usize,
    pub text: String,
}

impl Doc {
    pub fn parse(text: &str) -> Doc {
        let crlf = text.matches("\r\n").count();
        let eol = if crlf * 2 > text.matches('\n').count() { "\r\n" } else { "\n" };
        Doc { lines: text.split_inclusive('\n').map(str::to_owned).collect(), eol }
    }

    pub fn render(&self) -> String {
        self.lines.concat()
    }

    pub fn text(&self, i: usize) -> &str {
        self.lines[i].trim_end_matches(['\n', '\r'])
    }

    pub fn is_blank(&self, i: usize) -> bool {
        self.lines[i].trim_start_matches('\u{feff}').trim().is_empty()
    }

    pub fn set(&mut self, i: usize, text: &str) {
        let old = &self.lines[i];
        let ending = old[old.trim_end_matches(['\n', '\r']).len()..].to_owned();
        self.lines[i] = format!("{text}{ending}");
    }

    pub fn insert(&mut self, at: usize, new: &[String]) {
        if at > 0 && !new.is_empty() && !self.lines[at - 1].ends_with('\n') {
            self.lines[at - 1].push_str(self.eol);
        }
        let new = new.iter().map(|l| format!("{l}{}", self.eol));
        self.lines.splice(at..at, new);
    }

    pub fn replace(&mut self, range: Range<usize>, new: &[String]) {
        self.lines.drain(range.clone());
        self.insert(range.start, new);
    }

    /// Lines of the YAML frontmatter, fences included. Unclosed frontmatter counts as none.
    pub fn frontmatter(&self) -> Option<Range<usize>> {
        if self.lines.is_empty() || self.text(0).trim_start_matches('\u{feff}').trim_end() != "---" {
            return None;
        }
        (1..self.lines.len()).find(|&i| self.text(i).trim_end() == "---").map(|end| 0..end + 1)
    }

    pub fn frontmatter_value(&self, key: &str) -> Option<String> {
        let fm = self.frontmatter()?;
        fm.into_iter().find_map(|i| {
            let value = self.text(i).strip_prefix(key)?.trim_start().strip_prefix(':')?;
            Some(value.trim().trim_matches(['"', '\'']).to_owned())
        })
    }

    pub fn set_frontmatter_value(&mut self, key: &str, value: &str) {
        let line = format!("{key}: {value}");
        match self.frontmatter() {
            Some(fm) => {
                let found = fm
                    .clone()
                    .find(|&i| self.text(i).strip_prefix(key).is_some_and(|r| r.trim_start().starts_with(':')));
                match found {
                    Some(i) => self.set(i, &line),
                    None => self.insert(fm.end - 1, &[line]),
                }
            }
            None => {
                let bom = self.lines.first().is_some_and(|l| l.starts_with('\u{feff}'));
                if bom {
                    self.lines[0].remove(0);
                }
                let open = if bom { "\u{feff}---" } else { "---" };
                self.insert(0, &[open.into(), line, "---".into(), String::new()]);
            }
        }
    }

    /// For each line, whether it is prose. Frontmatter, code blocks and generated blocks
    /// are not. A code fence that is never closed is treated as ordinary text, otherwise
    /// one typo would hide the rest of the day.
    pub fn prose(&self) -> Vec<bool> {
        let n = self.lines.len();
        let mut prose = vec![true; n];
        let mut i = 0;
        if let Some(fm) = self.frontmatter() {
            prose[fm.clone()].fill(false);
            i = fm.end;
        }
        while i < n {
            let line = self.text(i);
            let end = if let Some((mark, len, _)) = fence(line) {
                (i + 1..n).find(|&j| fence(self.text(j)).is_some_and(|(m, l, info)| m == mark && l >= len && !info))
            } else if let Some(id) = marker_id(line, BEGIN) {
                (i + 1..n).find(|&j| marker_id(self.text(j), END) == Some(id))
            } else {
                None
            };
            if let Some(end) = end {
                prose[i..=end].fill(false);
                i = end;
            }
            i += 1;
        }
        prose
    }

    pub fn headings(&self) -> Vec<Heading> {
        let prose = self.prose();
        (0..self.lines.len())
            .filter(|&i| prose[i])
            .filter_map(|i| {
                let (level, text) = heading(self.text(i))?;
                Some(Heading { line: i, level, text: text.to_owned() })
            })
            .collect()
    }

    /// Body of the named section: from after its heading to the next heading of the same
    /// or a higher level, or to a generated block.
    pub fn section(&self, name: &str) -> Option<Range<usize>> {
        let headings = self.headings();
        let wanted = simplify(name);
        let matches = |h: &&Heading| simplify(&h.text) == wanted;
        let head =
            headings.iter().find(|h| h.level == 2 && matches(h)).or_else(|| headings.iter().find(|h| matches(h)))?;
        let start = head.line + 1;
        let next =
            headings.iter().find(|h| h.line >= start && h.level <= head.level).map_or(self.lines.len(), |h| h.line);
        let block = (start..next).find(|&i| marker_id(self.text(i), BEGIN).is_some());
        Some(start..block.unwrap_or(next))
    }

    /// Add lines at the end of a section, keeping one blank line before whatever follows.
    /// `tight` joins an existing list instead of starting a new paragraph.
    pub fn append_to(&mut self, section: Range<usize>, new: &[String], tight: bool) {
        let last = section.clone().rev().find(|&i| !self.is_blank(i));
        let mut block = Vec::new();
        let at = match last {
            Some(i) => {
                let line = self.text(i);
                let in_list = list_item(line.trim_start()).is_some() || line.starts_with([' ', '\t']);
                if !(tight && in_list) {
                    block.push(String::new());
                }
                i + 1
            }
            None => {
                block.push(String::new());
                section.start
            }
        };
        block.extend_from_slice(new);
        if at == section.end && section.end < self.lines.len() {
            block.push(String::new());
        }
        self.insert(at, &block);
    }

    /// Lines of a generated block, markers included. `None` unless both markers are there.
    pub fn block(&self, id: &str) -> Option<Range<usize>> {
        let begins = |i: &usize| marker_id(self.text(*i), BEGIN) == Some(id);
        let start = (0..self.lines.len()).find(begins)?;
        let end = (start + 1..self.lines.len())
            .take_while(|i| !begins(i))
            .find(|&i| marker_id(self.text(i), END) == Some(id))?;
        Some(start..end + 1)
    }

    pub fn has_marker(&self, id: &str) -> bool {
        (0..self.lines.len()).any(|i| [BEGIN, END].iter().any(|m| marker_id(self.text(i), m) == Some(id)))
    }
}

/// `(marker, length, has info string)` when the line opens or closes a code fence.
fn fence(line: &str) -> Option<(char, usize, bool)> {
    let t = line.trim_start_matches(' ');
    if line.len() - t.len() > 3 {
        return None;
    }
    let mark = t.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let len = t.chars().take_while(|&c| c == mark).count();
    let info = t[len..].trim();
    (len >= 3 && !(mark == '`' && info.contains('`'))).then_some((mark, len, !info.is_empty()))
}

/// The id in a marker comment. `kind` is `BEGIN` or `END`. Files written before the
/// application was renamed have `workos:` instead of `logme:`.
fn marker_id<'a>(line: &'a str, kind: &str) -> Option<&'a str> {
    let comment = line.trim().strip_prefix("<!-- ")?;
    let marker = comment.strip_prefix("logme:").or_else(|| comment.strip_prefix("workos:"))?;
    marker.strip_prefix(kind.strip_prefix("<!-- logme:")?)?.split_whitespace().next()
}

pub fn begins_block(line: &str) -> bool {
    marker_id(line, BEGIN).is_some()
}

pub fn heading(line: &str) -> Option<(usize, &str)> {
    let t = line.trim_start_matches('\u{feff}').trim_start_matches(' ');
    let level = t.bytes().take_while(|&b| b == b'#').count();
    let rest = &t[level..];
    if !(1..=6).contains(&level) || !(rest.is_empty() || rest.starts_with([' ', '\t'])) {
        return None;
    }
    Some((level, rest.trim().trim_end_matches('#').trim_end()))
}

/// Text after a `-`, `*`, `+` or `1.` marker.
pub fn list_item(trimmed: &str) -> Option<&str> {
    if let Some(rest) = trimmed.strip_prefix(['-', '*', '+']) {
        return (rest.is_empty() || rest.starts_with([' ', '\t'])).then(|| rest.trim());
    }
    let digits = trimmed.bytes().take_while(u8::is_ascii_digit).count();
    let rest = trimmed[digits..].strip_prefix(['.', ')'])?;
    (digits > 0 && rest.starts_with(' ')).then(|| rest.trim())
}

/// Case-insensitive, and typographic apostrophes match plain ones.
fn simplify(s: &str) -> String {
    s.replace('\u{2019}', "'").trim().trim_end_matches(':').to_lowercase()
}

/// Make captured text safe to place inside a section: headings would start a new section,
/// markers would look like a generated block, and an open fence would swallow the rest.
pub fn contain(text: &str) -> Vec<String> {
    contain_from(text, 6, str::trim_end)
}

/// The same for an entry that is edited. Deeper headings and line breaks written as two
/// spaces can be in there on purpose, and do no harm.
pub fn contain_edit(text: &str) -> Vec<String> {
    contain_from(text, 3, |line| line)
}

fn contain_from(text: &str, deepest: usize, tidy: fn(&str) -> &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut open: Option<(char, usize)> = None;
    for line in text.replace("\r\n", "\n").replace('\r', "\n").trim_matches('\n').lines() {
        let line = tidy(line);
        match (open, fence(line)) {
            (None, Some((mark, len, _))) => open = Some((mark, len)),
            (Some((mark, len)), Some((m, l, false))) if m == mark && l >= len => open = None,
            _ => {}
        }
        let special = heading(line).is_some_and(|(level, _)| level <= deepest)
            || ["<!-- logme:", "<!-- workos:"].iter().any(|m| line.trim_start().starts_with(m));
        if open.is_none() && special {
            let indent = line.len() - line.trim_start().len();
            out.push(format!("{}\\{}", &line[..indent], &line[indent..]));
        } else {
            out.push(line.to_owned());
        }
    }
    if let Some((mark, len)) = open {
        out.push(mark.to_string().repeat(len));
    }
    out
}

/// FNV-1a. Used to notice hand edits in generated blocks, not for security. Line endings
/// and trailing whitespace are ignored because sync tools change them.
pub fn checksum(text: &str) -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for line in text.trim().lines() {
        for b in line.trim_end().bytes().chain(*b"\n") {
            hash = (hash ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
    }
    format!("{hash:016x}")
}

//! Project Lodestone's laid-out lines to the terminal. Only frame membership
//! and form serialization need host DOM identities.
use lodestone::{PageFonts, Viewport};
use stele::backend::tty::TextGrid;
use stele::browser::{ControlNode, Focusable, Interactive, Page};
use stele::dom::{self, Dom, Node, NodeId};
use stele::fetch::{Request, Response, Url};
use stele::lodestone_host::{self as host, Session};
use stele::{frames, surface::Color};

const CELL_W: usize = 8;
const CELL_H: usize = 16;
const ROWS: usize = 24;
const MAX_ROWS: usize = 10000;
const MAX_COLS: usize = 2000;

pub(super) fn load_page(url: &Url, cols: usize) -> Page {
    let session = Session::default();
    match session.request(&Request::get(url.clone())) {
        Ok(response) => page(&session, response, cols),
        Err(message) => error_page(url, &message, cols),
    }
}

pub(super) fn from_response(response: Response, cols: usize) -> Page {
    page(&Session::default(), response, cols)
}

fn label(message: &str, cols: usize) -> TextGrid {
    let mut grid = TextGrid::blank(cols, 1);
    for (col, ch) in message
        .chars()
        .filter(|ch| !ch.is_control())
        .take(cols)
        .enumerate()
    {
        grid.put_char(0, col, ch, Color::BLACK, Color::WHITE);
    }
    grid
}

pub(super) fn error_page(url: &Url, message: &str, cols: usize) -> Page {
    Page::from_grid(url.clone(), label(message, cols), Vec::new(), Dom::new())
}

pub(super) fn dump_text(
    source: &str,
    cols: usize,
    stats: bool,
    scheme: stele::style::ColorScheme,
) -> String {
    let session = Session::default();
    let Ok(response) = session.request(&Request::get(super::resolve_url(source))) else {
        if stats {
            eprintln!(
                "{}",
                super::format_stats_line(super::StatsCounts::default(), 0)
            );
        }
        return String::new();
    };
    let dom = dom::parser::parse(&String::from_utf8_lossy(&response.body));
    let cols = cols.min(MAX_COLS);
    let mut counts = stats.then(|| {
        let sheets =
            stele::style::collect_author_sheets_for_viewport(&dom, (cols * CELL_W) as f32, scheme);
        (super::aggregate_stats(&sheets), 0)
    });
    let text = if let Some(id) = frames::find_frameset(&dom) {
        let mut ctx = FrameContext {
            session,
            remaining: 128,
            path: vec![response.final_url],
        };
        ctx.grid(&dom, id, cols, ROWS, 0).to_text()
    } else {
        project(
            &session,
            response,
            &dom,
            cols,
            counts.as_mut().map(|(_, missing)| missing),
        )
        .map(|(grid, _)| grid.to_text())
        .unwrap_or_default()
    };
    if let Some((css, missing)) = counts {
        eprintln!("{}", super::format_stats_line(css, missing));
    }
    text
}

fn page(session: &Session, response: Response, cols: usize) -> Page {
    let url = response.final_url.clone();
    let dom = dom::parser::parse(&String::from_utf8_lossy(&response.body));
    match project(session, response, &dom, cols.min(MAX_COLS), None) {
        Ok((grid, focusables)) => Page::from_grid(url, grid, focusables, dom),
        Err(e) => error_page(&url, &e, cols),
    }
}

fn color(rgb: u32) -> Color {
    Color::rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

fn cell(px: i32, size: usize) -> usize {
    (px.max(0) as usize + size / 2) / size
}

fn glyphs(text: &str, x: i32) -> impl Iterator<Item = char> + '_ {
    text.chars()
        .skip(x.saturating_neg().max(0) as usize / CELL_W)
        .filter(|ch| !ch.is_control() && !matches!(ch, '\u{fffc}' | '\u{2028}'))
        .map(|ch| if ch == '\u{a0}' { ' ' } else { ch })
}

/// Keep a word intact if it fits on a fresh row. Both sizing and painting
/// use these positions, so wrapped links and controls stay under the cursor.
/// Very long words still make progress, even on a one-column terminal.
fn cells(
    text: &str,
    x: i32,
    start: usize,
    cols: usize,
) -> impl Iterator<Item = (usize, char)> + '_ {
    // Clip in characters once for the entire run, before breaking words.
    let first = text
        .char_indices()
        .nth(x.saturating_neg().max(0) as usize / CELL_W)
        .map_or(text.len(), |(offset, _)| offset);
    let mut at = start;
    text[first..].split_inclusive(' ').flat_map(move |word| {
        let left = cols - at % cols;
        let len = word.trim_end_matches(' ').chars().take(cols + 1).count();
        if left < len && len <= cols {
            at += left;
        }
        let base = at;
        at += glyphs(word, 0).count();
        glyphs(word, 0)
            .enumerate()
            .map(move |(index, ch)| (base + index, ch))
    })
}

fn project(
    session: &Session,
    response: Response,
    dom: &Dom,
    cols: usize,
    missing: Option<&mut u32>,
) -> Result<(TextGrid, Vec<Focusable>), String> {
    if cols == 0 {
        return Ok((TextGrid::blank(0, 0), Vec::new()));
    }
    let width = (cols * CELL_W) as u32;
    let height = (ROWS * CELL_H) as u32;
    let _guard = host::render_guard();
    // Wrap against the actual terminal strike rather than proportional page
    // metrics. Lodestone still performs line breaking, shaping and reflow.
    let fonts = PageFonts::grid(|px| {
        use stele::text::{Metrics, TerminusFont};
        TerminusFont::new().line_height(px) as u32
    });
    let mut view = session.open_response(response, width, height, fonts)?;
    // The window reserves a scrollbar. A terminal gets its full column count.
    view.document_mut()
        .resize(Viewport::new(width, height))
        .map_err(|e| e.to_string())?;
    let (runs, rules) = lodestone::projection::terminal_runs(&view)?;
    let boxes = host::control_boxes(&view);
    drop(view);
    if missing.is_some() {
        stele::text::translit::reset_missing_glyph_count();
    }
    // Controls and text must share wrapping and hit testing. Project each
    // real widget as a terminal run before measuring any cell positions.
    let nodes = controls(dom);
    // A widget's native box is vertically aligned inside a shaped line.
    // Its replacement caption must share the line's baseline, even when
    // the box and line straddle a cell boundary.
    let mut anchors = std::collections::BTreeMap::new();
    for run in &runs {
        if run.text.contains('\u{fffc}') {
            anchors.entry(run.y).or_insert_with(Vec::new).push(run.x);
        }
    }
    let mut items: Vec<_> = runs.into_iter().map(|run| (run, None)).collect();
    let mut marks = std::collections::HashSet::new();
    for (index, x, y, _, height) in boxes {
        let Some(&node) = nodes.get(index) else {
            continue;
        };
        let Some(el) = dom.node(node.control_id).element() else {
            continue;
        };
        let action = node.form_id.and_then(|id| {
            dom.node(id)
                .element()
                .map(|form| form.attrs.get("action").unwrap_or(""))
        });
        let Some(text) = stele::layout::box_tree::control_label(dom, el, action) else {
            continue;
        };
        let kind = match el.name.as_str() {
            "button" => el.attrs.get("type").unwrap_or("submit"),
            "input" => el.attrs.get("type").unwrap_or("text"),
            other => other,
        };
        if matches!(kind, "checkbox" | "radio") {
            marks.insert((x, y));
        }
        let interactive = Interactive::FormControl {
            kind: kind.to_ascii_lowercase().into(),
            name: el.attrs.get("name").map(Into::into),
            form_action: action.map(Into::into),
        };
        let y = anchors
            .range(y.saturating_sub(CELL_H as i32 / 2)..=y.saturating_add(height as i32 / 2))
            .filter(|(_, starts)| starts.iter().any(|&start| start <= x))
            .min_by_key(|(&line, _)| line.abs_diff(y))
            .map_or(y, |(&line, _)| line);
        let run = host::TextRun {
            x,
            y,
            text,
            foreground: 0,
            background: None,
            href: None,
        };
        items.push((run, Some((node, interactive))));
    }
    // Lodestone can fold a checkmark into the following inline text.
    // Only consume a native marker at a known widget position. Preserve
    // literal Unicode checkmarks elsewhere in the document.
    for (run, control) in &mut items {
        if control.is_none() && marks.contains(&(run.x, run.y)) {
            if let Some(rest) = run.text.strip_prefix(['☑', '☐', '◉', '○']) {
                run.text = rest.to_owned();
            }
        }
        // Preserve the terminal's finite character repertoire, including
        // expansion of punctuation, before wrapping or measuring hit boxes.
        run.text.retain(|ch| !matches!(ch, '\u{fffc}' | '\u{2028}'));
        // A summary marker is laid out as the leading glyph of the label.
        if let Some(rest) = run.text.strip_prefix("▸ ") {
            run.text = format!("> {rest}");
        } else if let Some(rest) = run.text.strip_prefix("▾ ") {
            run.text = format!("v {rest}");
        }
        run.text = stele::text::translit::resolve(&run.text);
    }
    if let Some(count) = missing {
        *count = stele::text::translit::missing_glyph_count();
    }
    items.sort_by_key(|(run, control)| (cell(run.y, CELL_H), run.x, control.is_none()));
    let rows = items
        .iter()
        .map(|(run, _)| cell(run.y, CELL_H) + 1)
        .chain(
            rules
                .iter()
                .map(|&(_, _, y, _, h)| (y.max(0) as usize + h as usize).div_ceil(CELL_H)),
        )
        .max()
        .unwrap_or(0)
        .min(MAX_ROWS);
    // A proportional line can contain more characters than there are
    // terminal cells. Compute the extra rows before placing the controls,
    // so a wrapped span cannot overwrite the following line or its hit box.
    let mut offsets = vec![0; rows];
    let mut starts = Vec::with_capacity(items.len());
    for i in 0..items.len() {
        if items
            .get(i + 1)
            .is_none_or(|next| cell(next.0.y, CELL_H) != cell(items[i].0.y, CELL_H))
        {
            // A trailing space alone should never force an extra row.
            let text = &mut items[i].0.text;
            text.truncate(text.trim_end_matches(' ').len());
        }
        let run = &items[i].0;
        // Inline widgets can start partway into the placeholder cell.
        // Use the cell containing their leading edge for both paint and focus.
        let x = if items[i].1.is_some() {
            run.x.max(0) as usize / CELL_W
        } else {
            cell(run.x, CELL_W)
        };
        let start = offsets
            .get_mut(cell(run.y, CELL_H))
            .filter(|_| x < cols)
            .map(|end| {
                let start = x.max(*end);
                let mut positions = cells(&run.text, run.x, start, cols);
                let Some((first, _)) = positions.next() else {
                    return start;
                };
                *end = positions.last().map_or(first + 1, |(pos, _)| pos + 1);
                first
            });
        starts.push(start);
    }
    let mut extra = 0;
    for end in &mut offsets {
        let spill = end.saturating_sub(1) / cols;
        *end = extra;
        extra += spill;
    }
    let rows = (rows + extra).min(MAX_ROWS);
    let mut grid = TextGrid::blank(cols, rows);
    // Paint box edges before text so narrow cells retain readable labels.
    // Offsets include rows inserted by wrapping preceding text.
    let row_at = |row: usize| row + offsets.get(row).copied().unwrap_or(extra);
    let mut budget = rows * cols;
    for (edges, x, y, w, h) in rules {
        let left = cell(x, CELL_W);
        let top = row_at(cell(y, CELL_H));
        if left >= cols || top >= rows || w == 0 || h == 0 || x < 0 || y < 0 {
            continue;
        }
        let right = (x.max(0) as usize + w as usize)
            .div_ceil(CELL_W)
            .saturating_sub(1);
        let bottom = row_at(
            (y.max(0) as usize + h as usize)
                .div_ceil(CELL_H)
                .saturating_sub(1),
        );
        // Shared borders have to snap to the same position as the next
        // cell's start. A separated cell keeps its last edge inside its box.
        let right = if edges & 16 != 0 {
            cell(x.saturating_add_unsigned(w), CELL_W)
        } else {
            right
        };
        let right = right.max(left);
        let bottom = bottom.max(top);
        let mut put = |row, col, ch| {
            grid.put_char(row, col, ch, Color::BLACK, Color::WHITE);
        };
        let cost = 2 * (right.min(cols) - left + bottom.min(rows) - top + 2);
        if cost > budget {
            break;
        }
        budget -= cost;
        for x in left..=right.min(cols - 1) {
            if edges & 1 != 0 {
                put(top, x, '─');
            }
            if edges & 4 != 0 && bottom < rows {
                put(bottom, x, '─');
            }
        }
        for y in top..=bottom.min(rows - 1) {
            if edges & 8 != 0 {
                put(y, left, '│');
            }
            if edges & 2 != 0 && right < cols {
                put(y, right, '│');
            }
        }
        for (y, x, mask, ch) in [
            (top, left, 9, '┌'),
            (top, right, 3, '┐'),
            (bottom, left, 12, '└'),
            (bottom, right, 6, '┘'),
        ] {
            if edges & mask == mask && y < rows && x < cols {
                put(y, x, ch);
            }
        }
    }
    let mut focusables: Vec<Focusable> = Vec::new();
    let mut previous_link = false;
    for ((run, control), start) in items.into_iter().zip(starts) {
        let line = cell(run.y, CELL_H);
        let Some(start) = start else { continue };
        let base = line + offsets[line];
        let fg = color(run.foreground);
        let bg = run.background.map(color).unwrap_or(Color::WHITE);
        let mut spans = Vec::new();
        let mut end = start;
        for (pos, ch) in cells(&run.text, run.x, start, cols) {
            let row = base + pos / cols;
            if row >= rows {
                break;
            }
            let col = pos % cols;
            grid.put_char(row, col, ch, fg, bg);
            if run.href.is_some() || control.is_some() {
                if col == 0 || pos == start || end != pos {
                    spans.push((col, row, 1, 1));
                } else if let Some(span) = spans.last_mut() {
                    span.2 += 1;
                }
            }
            end = pos + 1;
        }
        if end == start {
            continue;
        }
        let row = base + start / cols;
        let bottom = base + (end - 1) / cols + 1;
        let (left, width) = if bottom == row + 1 {
            (start % cols, end - start)
        } else {
            (0, cols)
        };
        let rect = (left, row, width, bottom - row);
        if let Some((node, interactive)) = control {
            focusables.push(Focusable {
                rect_cells: rect,
                cell_spans: spans,
                interactive,
                control_node: Some(node),
            });
            previous_link = false;
        } else if let Some(href) = run.href {
            if previous_link {
                if let Some(last) = focusables.last_mut() {
                    if matches!(&last.interactive, Interactive::Link { href: h } if h.as_ref() == href)
                    {
                        let (x, y, w, h) = last.rect_cells;
                        let left = x.min(rect.0);
                        let top = y.min(row);
                        last.rect_cells = (
                            left,
                            top,
                            (x + w).max(rect.0 + width) - left,
                            (y + h).max(bottom) - top,
                        );
                        last.cell_spans.extend(spans);
                        continue;
                    }
                }
            }
            focusables.push(Focusable {
                rect_cells: rect,
                cell_spans: spans,
                interactive: Interactive::Link { href: href.into() },
                control_node: None,
            });
            previous_link = true;
        } else {
            previous_link = false;
        }
    }
    focusables.sort_by_key(|f| (f.rect_cells.1, f.rect_cells.0));
    Ok((grid, focusables))
}

// Match lode_next's preorder, including controls omitted from the painted
// geometry (e.g. disabled controls). Hidden inputs still serialize via Dom.
fn controls(dom: &Dom) -> Vec<ControlNode> {
    let mut stack = vec![(dom.root(), None)];
    let mut result = Vec::new();
    while let Some((id, mut form_id)) = stack.pop() {
        let Node::Element(el) = dom.node(id) else {
            continue;
        };
        match el.name.as_str() {
            "form" => form_id = Some(id),
            "input" | "button" | "select" | "textarea"
                if !el
                    .attrs
                    .get("type")
                    .is_some_and(|s| s.eq_ignore_ascii_case("hidden")) =>
            {
                result.push(ControlNode {
                    control_id: id,
                    form_id,
                });
            }
            _ => {}
        }
        stack.extend(el.children.iter().rev().map(|&child| (child, form_id)));
    }
    result
}

struct FrameContext {
    session: Session,
    remaining: usize,
    path: Vec<Url>,
}

impl FrameContext {
    fn grid(&mut self, dom: &Dom, id: NodeId, cols: usize, rows: usize, depth: usize) -> TextGrid {
        let Node::Element(el) = dom.node(id) else {
            return TextGrid::blank(0, 0);
        };
        let widths = frames::compute_track_extents(el.attrs.get("cols"), (cols * CELL_W) as f32);
        let heights = frames::compute_track_extents(el.attrs.get("rows"), (rows * CELL_H) as f32);
        let mut children = el.children.iter().filter_map(|&id| {
            let el = dom.node(id).element()?;
            matches!(el.name.as_str(), "frame" | "frameset").then_some((id, el))
        });
        let mut canvas = TextGrid::blank(cols, rows);
        let mut top = 0;
        for h in heights {
            let height = (h / CELL_H as f32).round() as usize;
            let mut left = 0;
            for &w in &widths {
                let Some((child, element)) = children.next() else {
                    return canvas;
                };
                let width = (w / CELL_W as f32).round() as usize;
                let grid = if self.remaining == 0 {
                    label("[frame budget exhausted]", width)
                } else if depth + 1 >= 6 {
                    label("[frame depth limit]", width)
                } else {
                    self.remaining -= 1;
                    if element.name.as_str() == "frameset" {
                        self.grid(dom, child, width, height, depth + 1)
                    } else if let Some(src) = element
                        .attrs
                        .get("src")
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    {
                        self.child(src, width, height, depth + 1)
                    } else {
                        label(
                            &format!("[{}]", element.attrs.get("name").unwrap_or("frame")),
                            width,
                        )
                    }
                };
                canvas.blit(&grid, left, top);
                left += width;
            }
            top += height;
        }
        canvas
    }

    fn child(&mut self, src: &str, cols: usize, rows: usize, depth: usize) -> TextGrid {
        let unavailable = || label("[frame unavailable]", cols);
        let Ok(req) = host::follow(self.path.last().unwrap().as_str(), src) else {
            return unavailable();
        };
        if self.path.contains(&req.url) {
            return label("[frame cycle]", cols);
        }
        let Ok(response) = self.session.request(&req) else {
            return unavailable();
        };
        let dom = dom::parser::parse(&String::from_utf8_lossy(&response.body));
        if let Some(id) = frames::find_frameset(&dom) {
            self.path.push(response.final_url);
            let grid = self.grid(&dom, id, cols, rows, depth);
            self.path.pop();
            grid
        } else {
            project(&self.session, response, &dom, cols, None)
                .map(|(grid, _)| grid)
                .unwrap_or_else(|_| unavailable())
        }
    }
}

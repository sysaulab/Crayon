//! Shared geometry for the project-list welcome screen.
//!
//! Dimensions are physical pixels; every logical size is multiplied by the
//! window's scale factor. The list is left of the details pane.

use crate::welcome::WelcomeRow;

pub(crate) type Rect = (f32, f32, f32, f32);

const TOP_MARGIN: f32 = 14.0;

#[derive(Clone)]
pub(crate) struct RowGeometry {
    pub rect: Rect,
    pub index: usize,
    pub heading: bool,
    pub group: String,
}

#[derive(Clone)]
pub(crate) struct WelcomeGeometry {
    /// New Project, Open, Settings, Open Folder.
    pub actions: [Rect; 4],
    pub list_heading: Rect,
    pub list_viewport: Rect,
    pub rows: Vec<RowGeometry>,
    pub content_height: f32,
    pub max_scroll: f32,
    pub details: Rect,
    pub details_heading: Rect,
    pub details_body: Rect,
    /// Play, Edit, Share, Delete.
    pub details_actions: [Rect; 4],
    pub row_height: f32,
    pub row_stride: f32,
    pub heading_height: f32,
}

pub(crate) fn layout(width: f32, height: f32, scale: f32, rows: &[WelcomeRow]) -> WelcomeGeometry {
    let s = scale.max(0.5);
    let margin = 30.0 * s;
    let gap = 12.0 * s;
    let title_h = 44.0 * s;
    let subtitle_h = 22.0 * s;
    let button_h = 38.0 * s;
    let heading_h = 26.0 * s;
    let row_height = 46.0 * s;
    let row_gap = 4.0 * s;
    let row_stride = row_height + row_gap;

    let w = width.max(320.0);
    let h = height.max(320.0);

    let primary_y = TOP_MARGIN * s + title_h + subtitle_h + gap;
    let action_y = primary_y;
    let new_w = 170.0 * s;
    let small_w = 118.0 * s;
    let actions = [
        (margin, action_y, margin + new_w, action_y + button_h),
        (
            margin + new_w + gap,
            action_y,
            margin + new_w + gap + small_w,
            action_y + button_h,
        ),
        (
            margin + new_w + small_w + gap * 2.0,
            action_y,
            margin + new_w + small_w * 2.0 + gap * 2.0,
            action_y + button_h,
        ),
        (
            margin + new_w + small_w * 2.0 + gap * 3.0,
            action_y,
            margin + new_w + small_w * 3.0 + gap * 3.0,
            action_y + button_h,
        ),
    ];

    let content_top = action_y + button_h + gap * 1.6;
    let footer_h = 22.0 * s;
    let content_bottom = (h - margin - footer_h).max(content_top + 80.0 * s);
    let list_w = ((w - margin * 2.0 - gap) * 0.58).max(260.0 * s);
    let list_x = margin;
    let details_x = list_x + list_w + gap;
    let details_w = (w - margin - details_x).max(200.0 * s);

    let list_heading = (list_x, content_top, list_w, heading_h);
    let viewport_y = content_top + heading_h + 6.0 * s;
    let list_viewport = (list_x, viewport_y, list_x + list_w, content_bottom);

    let mut y = viewport_y;
    let mut row_geom = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        match row {
            WelcomeRow::Heading(label) => {
                row_geom.push(RowGeometry {
                    rect: (list_x, y, list_x + list_w, y + heading_h),
                    index,
                    heading: true,
                    group: label.clone(),
                });
                y += heading_h + 2.0 * s;
            }
            WelcomeRow::Entry {
                label,
                index: entry_index,
                ..
            } => {
                row_geom.push(RowGeometry {
                    rect: (
                        list_x + 4.0 * s,
                        y,
                        list_x + list_w - 4.0 * s,
                        y + row_height,
                    ),
                    index: *entry_index,
                    heading: false,
                    group: label.clone(),
                });
                y += row_stride;
            }
        }
    }
    let content_height = (y - viewport_y).max(0.0);
    let max_scroll = (content_height - (content_bottom - viewport_y)).max(0.0);

    let details = (details_x, content_top, w - margin, content_bottom);
    let details_heading = (details_x, content_top, w - margin, content_top + heading_h);
    let action_h = 38.0 * s;
    let action_w = ((details_w - gap * 3.0) / 4.0).max(1.0);
    let actions_y = content_bottom - action_h;
    let details_actions = [
        (
            details_x,
            actions_y,
            details_x + action_w,
            actions_y + action_h,
        ),
        (
            details_x + action_w + gap,
            actions_y,
            details_x + action_w * 2.0 + gap,
            actions_y + action_h,
        ),
        (
            details_x + action_w * 2.0 + gap * 2.0,
            actions_y,
            details_x + action_w * 3.0 + gap * 2.0,
            actions_y + action_h,
        ),
        (
            details_x + action_w * 3.0 + gap * 3.0,
            actions_y,
            details_x + action_w * 4.0 + gap * 3.0,
            actions_y + action_h,
        ),
    ];

    WelcomeGeometry {
        actions,
        list_heading,
        list_viewport,
        rows: row_geom,
        content_height,
        max_scroll,
        details,
        details_heading,
        details_body: (
            details_x,
            content_top + heading_h,
            w - margin,
            actions_y - gap,
        ),
        details_actions,
        row_height,
        row_stride,
        heading_height: heading_h,
    }
}

/// The row geometry under a point, accounting for scrolling.
pub(crate) fn row_at(
    geometry: &WelcomeGeometry,
    x: f32,
    y: f32,
    scroll: f32,
) -> Option<&RowGeometry> {
    if x < geometry.list_viewport.0
        || x > geometry.list_viewport.2
        || y < geometry.list_viewport.1
        || y > geometry.list_viewport.3
    {
        return None;
    }
    let sy = y - geometry.list_viewport.1 + scroll;
    geometry.rows.iter().find(|row| {
        let top = row.rect.1 - geometry.list_viewport.1;
        sy >= top && sy <= top + (row.rect.3 - row.rect.1)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> Vec<WelcomeRow> {
        vec![
            WelcomeRow::Heading("Mine".into()),
            WelcomeRow::Entry {
                label: "Mine".into(),
                index: 0,
                entry: crate::welcome::WelcomeEntry {
                    label: "A".into(),
                    path: None,
                    stem: None,
                    kind: crate::welcome::WelcomeEntryKind::UserProject,
                    description: String::new(),
                    version: String::new(),
                    authors: Vec::new(),
                    tags: Vec::new(),
                    entry: String::new(),
                    subtitle: String::new(),
                    read_only: false,
                },
            },
        ]
    }

    #[test]
    fn panes_do_not_overlap() {
        let g = layout(900.0, 680.0, 2.0, &rows());
        assert!(g.list_viewport.2 <= g.details.0);
        assert!(g.details_actions[0].1 < g.details.3);
    }

    #[test]
    fn hit_testing_accounts_for_scroll() {
        let g = layout(900.0, 680.0, 1.0, &rows());
        let row = &g.rows[1];
        assert!(row_at(&g, row.rect.0 + 5.0, row.rect.1 + 5.0, 0.0).is_some());
        assert!(row_at(&g, row.rect.0 + 5.0, row.rect.1 + 5.0, 200.0).is_none());
    }
}

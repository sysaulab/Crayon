//! Platform-neutral geometry for the welcome screen's two script columns.
//! The winit view uses it directly; tests use it on every platform.

#![allow(dead_code)]

pub(crate) type Rect = (f32, f32, f32, f32);

#[derive(Clone)]
pub(crate) struct ColumnGeometry {
    pub heading: Rect,
    pub viewport: Rect,
    pub rows: Vec<Rect>,
    pub max_scroll: f32,
    pub content_height: f32,
}

#[derive(Clone)]
pub(crate) struct WelcomeGeometry {
    /// New Crayon, New Lua, Open, Settings, Open Folder.
    pub actions: [Rect; 5],
    pub left: ColumnGeometry,
    pub right: ColumnGeometry,
    pub copy_hint: Rect,
    pub row_height: f32,
    pub row_stride: f32,
}

/// Distance above the welcome title. Half the side/bottom margin so the title
/// block sits higher with more breathing room below it.
pub(crate) const TOP_MARGIN: f32 = 15.0;

pub(crate) fn layout(
    width: f32,
    height: f32,
    scale: f32,
    left_rows: usize,
    right_rows: usize,
) -> WelcomeGeometry {
    let s = scale.max(0.5);
    let w = width.max(1.0);
    let h = height.max(1.0);
    let margin = 30.0 * s;
    let gap = 14.0 * s;
    let title_h = 38.0 * s;
    let subtitle_h = 22.0 * s;
    let button_h = 36.0 * s;
    let heading_h = 20.0 * s;
    let row_height = 34.0 * s;
    let row_gap = 4.0 * s;
    let row_stride = row_height + row_gap;

    let primary_top = TOP_MARGIN * s + title_h + subtitle_h + gap * 2.1;
    let button_w = ((w - 2.0 * margin - 2.0 * gap) / 3.0).max(1.0);
    let actions = [
        (margin, primary_top, button_w, button_h),
        (margin + button_w + gap, primary_top, button_w, button_h),
        (
            margin + (button_w + gap) * 2.0,
            primary_top,
            button_w,
            button_h,
        ),
        (margin, primary_top + button_h + gap, button_w, button_h),
        (
            margin + button_w + gap,
            primary_top + button_h + gap,
            button_w,
            button_h,
        ),
    ];

    let copy_hint_y = (h - margin - 14.0 * s).max(0.0);
    let columns_top = (primary_top + (button_h + gap) * 2.0 + gap * 1.4).max(0.0);
    let columns_bottom = (copy_hint_y - gap).max(0.0);
    let col_w = ((w - 2.0 * margin - gap) / 2.0).max(1.0);

    let column = |x: f32, rows: usize| {
        let heading = (x, columns_top, col_w, heading_h);
        let viewport_y = (columns_top + heading_h + 4.0 * s).min(columns_bottom);
        let viewport = (x, viewport_y, col_w, (columns_bottom - viewport_y).max(0.0));
        let row_rects = (0..rows)
            .map(|index| {
                (
                    x + 4.0 * s,
                    viewport.1 + index as f32 * row_stride,
                    (col_w - 8.0 * s).max(1.0),
                    row_height,
                )
            })
            .collect();
        let content_height = rows as f32 * row_stride;
        let max_scroll = (content_height - viewport.3).max(0.0);
        ColumnGeometry {
            heading,
            viewport,
            rows: row_rects,
            max_scroll,
            content_height,
        }
    };

    WelcomeGeometry {
        actions,
        left: column(margin, left_rows),
        right: column(margin + col_w + gap, right_rows),
        copy_hint: (margin, copy_hint_y, w - 2.0 * margin, 14.0 * s),
        row_height,
        row_stride,
    }
}

/// The row under `(x, y)` in a column, accounting for scrolling and row gaps.
pub(crate) fn row_index_at(column: &ColumnGeometry, x: f32, y: f32, scroll: f32) -> Option<usize> {
    let (vx, vy, vw, vh) = column.viewport;
    if x < vx || x > vx + vw || y < vy || y > vy + vh {
        return None;
    }
    let stride = if column.rows.len() >= 2 {
        column.rows[1].1 - column.rows[0].1
    } else {
        column.rows.first().map_or(0.0, |row| row.3 + 4.0)
    };
    if stride <= 0.0 {
        return None;
    }
    let offset = y - vy + scroll;
    let index = (offset / stride).floor();
    if index < 0.0 {
        return None;
    }
    let index = index as usize;
    if index >= column.rows.len() {
        return None;
    }
    let within = offset - index as f32 * stride;
    (within <= column.rows[index].3).then_some(index)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rects_overlap(a: Rect, b: Rect) -> bool {
        a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
    }

    #[test]
    fn columns_fill_width_and_grow_with_window() {
        let small = layout(900.0, 680.0, 1.0, 3, 5);
        let large = layout(1200.0, 900.0, 1.0, 3, 5);
        assert!((large.left.viewport.2 - large.right.viewport.2).abs() < 0.01);
        assert!(large.left.viewport.2 > small.left.viewport.2);
        assert!(large.left.viewport.3 > small.left.viewport.3);
        assert!(small.left.viewport.1 + small.left.viewport.3 <= small.copy_hint.1);
        assert!(small.right.viewport.1 + small.right.viewport.3 <= small.copy_hint.1);
        assert!(small.left.viewport.0 + small.left.viewport.2 <= small.right.viewport.0);
    }

    #[test]
    fn minimum_size_layout_is_positive() {
        let geo = layout(560.0, 460.0, 1.0, 10, 3);
        for rect in [
            geo.left.heading,
            geo.left.viewport,
            geo.right.heading,
            geo.right.viewport,
        ] {
            assert!(rect.2 > 0.0 && rect.3 > 0.0, "{rect:?}");
        }
        assert!(geo.left.max_scroll > 0.0);
    }

    #[test]
    fn row_hit_test_respects_scroll_and_clip() {
        let geo = layout(900.0, 680.0, 1.0, 20, 3);
        let column = &geo.left;
        let x = column.viewport.0 + 2.0;
        assert_eq!(
            row_index_at(column, x, column.viewport.1 + 2.0, 0.0),
            Some(0)
        );
        let scrolled_y = column.viewport.1 + 2.0;
        assert_eq!(
            row_index_at(column, x, scrolled_y, geo.row_stride * 5.0),
            Some(5)
        );
        // A point in the gap between rows.
        let gap_y = column.viewport.1 + geo.row_height + 1.0;
        assert_eq!(row_index_at(column, x, gap_y, 0.0), None);
        // Outside the viewport.
        assert_eq!(row_index_at(column, x, column.viewport.1 - 5.0, 0.0), None);
    }

    #[test]
    fn empty_column_does_not_scroll() {
        let geo = layout(900.0, 680.0, 1.0, 0, 1);
        assert_eq!(geo.left.max_scroll, 0.0);
        assert!(geo.left.rows.is_empty());
    }

    #[test]
    fn open_folder_sits_to_the_right_of_settings() {
        let geo = layout(900.0, 680.0, 1.0, 2, 2);
        let settings = geo.actions[3];
        let open_folder = geo.actions[4];
        assert!((open_folder.1 - settings.1).abs() < 0.01);
        assert!(open_folder.0 > settings.0);
        assert!(!rects_overlap(settings, open_folder));
    }

    #[test]
    fn actions_are_above_the_columns() {
        let geo = layout(900.0, 680.0, 1.0, 4, 4);
        for action in geo.actions {
            assert!(!rects_overlap(action, geo.left.viewport));
            assert!(!rects_overlap(action, geo.right.viewport));
        }
    }

    #[test]
    fn rows_stay_inside_the_minimum_window_width() {
        let geo = layout(560.0, 460.0, 1.0, 8, 12);
        for column in [&geo.left, &geo.right] {
            for row in &column.rows {
                assert!(row.0 >= 0.0, "row starts left of the window: {row:?}");
                assert!(
                    row.0 + row.2 <= 560.0,
                    "row extends past the window: {row:?}"
                );
            }
        }
    }

    #[test]
    fn viewport_never_extends_below_the_footer() {
        for height in [200.0, 300.0, 460.0, 680.0] {
            let geo = layout(560.0, height, 1.0, 5, 5);
            for column in [&geo.left, &geo.right] {
                assert!(
                    column.viewport.1 + column.viewport.3 <= geo.copy_hint.1 + 0.01,
                    "viewport overlaps the footer at height {height}"
                );
            }
        }
    }

    #[test]
    fn last_row_is_reachable_at_max_scroll() {
        let geo = layout(560.0, 460.0, 1.0, 40, 40);
        for column in [&geo.left, &geo.right] {
            let last = column.rows.last().expect("rows");
            let y = last.1 - column.max_scroll;
            assert!(y >= column.viewport.1 - 0.01);
            assert!(y + last.3 <= column.viewport.1 + column.viewport.3 + 0.01);
        }
    }

    #[test]
    fn geometry_is_contained_at_display_scales() {
        for scale in [0.5, 1.0, 2.0] {
            let width = 560.0 * scale;
            let height = 460.0 * scale;
            let geo = layout(width, height, scale, 6, 6);
            for action in geo.actions {
                assert!(action.0 >= 0.0 && action.1 >= 0.0);
                assert!(action.0 + action.2 <= width + 0.01);
                assert!(action.1 + action.3 <= height + 0.01);
            }
            for column in [&geo.left, &geo.right] {
                assert!(column.viewport.2 > 0.0);
                assert!(column.viewport.3 >= 0.0);
                assert!(column.viewport.0 + column.viewport.2 <= width + 0.01);
                assert!(column.viewport.1 + column.viewport.3 <= height + 0.01);
            }
        }
    }
}

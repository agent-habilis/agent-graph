//! Two-pass box layout: measure (bottom-up, cached), then arrange (top-down).
//! Sizes are cells, and one `flex` number is both grow and shrink.

use std::iter::Enumerate;
use std::slice;

use crate::tui::arena::Arena;
use crate::tui::node_id::NodeId;
use crate::tui::tag::Tag;
use crate::tui::tui_node::TuiNode;
use crate::tui::width::{string_width, wrap_text};
use crate::tui::wrap::Wrap;
use crate::view::{Align, Border, Justify, Layout, Position, Side};

pub(crate) fn frame_of(node: &TuiNode) -> i32 {
    i32::from(node.border != Border::None)
}

pub(crate) fn is_text(tag: Tag) -> bool {
    matches!(tag, Tag::Text)
}

/// `value < 0` is "auto", otherwise cells.
pub(crate) fn resolve_dim(value: i32, _basis: i32) -> i32 {
    if value < 0 { -1 } else { value }
}

pub(crate) fn text_of(node: &TuiNode) -> String {
    node.text.clone().unwrap_or_default()
}

pub(crate) fn measure(arena: &mut Arena, epoch: i64, id: NodeId, avail_w: i32, avail_h: i32) {
    {
        let node = arena.get(id);
        if node.m_epoch == epoch && node.m_avail_w == avail_w && node.m_avail_h == avail_h {
            return;
        }
    }
    let (tag, visible) = {
        let node = arena.node_mut(id);
        node.m_epoch = epoch;
        node.m_avail_w = avail_w;
        node.m_avail_h = avail_h;
        (node.tag, node.visible)
    };
    if tag == Tag::Hole || !visible {
        let node = arena.node_mut(id);
        node.mw = 0;
        node.mh = 0;
        return;
    }
    if is_text(tag) {
        measure_text(arena, id, avail_w, avail_h);
    } else {
        measure_box(arena, epoch, id, avail_w, avail_h);
    }
}

pub(crate) fn measure_text(arena: &mut Arena, id: NodeId, avail_w: i32, avail_h: i32) {
    let (own_w, own_h, wrap, text) = {
        let node = arena.get(id);
        (
            resolve_dim(node.width, avail_w),
            resolve_dim(node.height, avail_h),
            node.wrap,
            text_of(node),
        )
    };
    let wrap_width = if own_w >= 0 { own_w } else { avail_w };
    let lines: Vec<String> =
        wrap_text(&text, usize::try_from(wrap_width.max(0)).unwrap_or(0), wrap).collect();
    let widths = lines
        .iter()
        .map(|line| i32::try_from(string_width(line)).unwrap_or(i32::MAX));
    let widest = widths.max().unwrap_or(0);
    let node = arena.node_mut(id);
    let line_count = i32::try_from(lines.len()).unwrap_or(i32::MAX);
    node.lines = Some(lines);
    node.mw = if own_w >= 0 {
        own_w
    } else {
        widest.min(avail_w)
    };
    node.mh = if own_h >= 0 { own_h } else { line_count };
}

pub(crate) fn measure_box(arena: &mut Arena, epoch: i64, id: NodeId, avail_w: i32, avail_h: i32) {
    let (own_w, own_h, frame, pad_h, pad_v, layout, gap, children) = {
        let node = arena.get(id);
        let frame = frame_of(node);
        let children: Vec<_> = arena.children(id).collect();
        (
            resolve_dim(node.width, avail_w),
            resolve_dim(node.height, avail_h),
            frame,
            2 * frame + i32::from(node.padding.left) + i32::from(node.padding.right),
            2 * frame + i32::from(node.padding.top) + i32::from(node.padding.bottom),
            node.layout,
            i32::from(node.gap),
            children,
        )
    };
    let _ = frame;
    let inner_w = ((if own_w >= 0 { own_w } else { avail_w }) - pad_h).max(0);
    let inner_h = ((if own_h >= 0 { own_h } else { avail_h }) - pad_v).max(0);

    let row = layout == Layout::Row;
    let mut main = 0;
    let mut cross = 0;
    let mut count = 0i32;
    for child in &children {
        if !arena.get(*child).in_flow() {
            continue;
        }
        measure(arena, epoch, *child, inner_w, inner_h);
        let node = arena.get(*child);
        main += if row { node.mw } else { node.mh };
        cross = cross.max(if row { node.mh } else { node.mw });
        count += 1;
    }
    if count > 1 {
        main += gap * (count - 1);
    }

    let node = arena.node_mut(id);
    node.mw = if own_w >= 0 {
        own_w
    } else {
        (if row { main } else { cross }) + pad_h
    };
    node.mh = if own_h >= 0 {
        own_h
    } else {
        (if row { cross } else { main }) + pad_v
    };
}

pub(crate) fn arrange(
    arena: &mut Arena,
    epoch: i64,
    id: NodeId,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
) {
    {
        let node = arena.node_mut(id);
        node.lx = left;
        node.ly = top;
        node.lw = width;
        node.lh = height;
    }
    let (tag, visible) = {
        let node = arena.get(id);
        (node.tag, node.visible)
    };
    if tag == Tag::Hole || !visible {
        return;
    }
    if is_text(tag) {
        let (wrap, needs_wrap, text) = {
            let node = arena.get(id);
            (
                node.wrap,
                node.wrap != Wrap::None || node.lines.is_none(),
                text_of(node),
            )
        };
        if needs_wrap {
            let lines: Vec<String> =
                wrap_text(&text, usize::try_from(width.max(0)).unwrap_or(0), wrap).collect();
            arena.node_mut(id).lines = Some(lines);
        }
        return;
    }
    let (frame, pad) = {
        let node = arena.get(id);
        (frame_of(node), node.padding)
    };
    arrange_children(
        arena,
        epoch,
        id,
        left + frame + i32::from(pad.left),
        top + frame + i32::from(pad.top),
        (width - 2 * frame - i32::from(pad.left) - i32::from(pad.right)).max(0),
        (height - 2 * frame - i32::from(pad.top) - i32::from(pad.bottom)).max(0),
    );
}

/// A child with a position of its own, wires, or a child that is not shown.
fn arrange_out_of_flow(
    arena: &mut Arena,
    epoch: i64,
    child: NodeId,
    cx: i32,
    cy: i32,
    cw: i32,
    ch: i32,
) {
    let (tag, position, visible) = {
        let node = arena.get(child);
        (node.tag, node.position, node.visible)
    };
    let (screen_width, screen_height) = arena.screen;
    match position {
        Position::At(x, y) if visible => {
            measure(arena, epoch, child, cw, ch);
            let node = arena.get(child);
            let (width, height) = (node.mw, node.mh);
            arrange(arena, epoch, child, cx + x, cy + y, width, height);
        }
        Position::Fixed(side) if visible => {
            measure(arena, epoch, child, screen_width, screen_height);
            let height = arena.get(child).mh;
            let top = match side {
                Side::Top => 0,
                Side::Bottom => screen_height - height,
            };
            arrange(arena, epoch, child, 0, top, screen_width, height);
        }
        Position::At(..) | Position::Fixed(_) | Position::Flow => {
            let node = arena.node_mut(child);
            (node.lx, node.ly) = (cx, cy);
            (node.lw, node.lh) = if tag == Tag::Wires { (cw, ch) } else { (0, 0) };
        }
    }
}

pub(crate) fn arrange_children(
    arena: &mut Arena,
    epoch: i64,
    node_id: NodeId,
    cx: i32,
    cy: i32,
    cw: i32,
    ch: i32,
) {
    let all_children: Vec<NodeId> = arena.children(node_id).collect();
    let mut kids = Vec::new();
    let (scroll_x, scroll_y) = arena.get(node_id).scroll;
    let (cx, cy) = (cx - scroll_x, cy - scroll_y);
    for child in all_children {
        if arena.get(child).in_flow() {
            kids.push(child);
        } else {
            arrange_out_of_flow(arena, epoch, child, cx, cy, cw, ch);
        }
    }
    if kids.is_empty() {
        return;
    }

    let (layout, gap, justify, align) = {
        let node = arena.get(node_id);
        (node.layout, i32::from(node.gap), node.justify, node.align)
    };
    let row = layout == Layout::Row;
    let avail_main = if row { cw } else { ch };
    let avail_cross = if row { ch } else { cw };

    let mut main: Vec<i32> = Vec::with_capacity(kids.len());
    let mut flex_total: u32 = 0;
    let mut used = gap * (i32::try_from(kids.len()).unwrap_or(i32::MAX) - 1);
    for &kid in &kids {
        measure(arena, epoch, kid, cw, ch);
        let node = arena.get(kid);
        let size = if row { node.mw } else { node.mh };
        main.push(size);
        used += size;
        flex_total += u32::from(node.flex);
    }

    let leftover = avail_main - used;
    if flex_total > 0 && leftover != 0 {
        distribute_flex(arena, &kids, &mut main, leftover, flex_total);
    }

    let mut slack = avail_main;
    for size in &main {
        slack -= size;
    }
    let kids_len = i32::try_from(kids.len()).unwrap_or(i32::MAX);
    slack -= gap * (kids_len - 1);

    let mut offset = 0;
    let mut spacing = gap;
    if slack > 0 {
        match justify {
            Justify::Center => offset = slack / 2,
            Justify::End => offset = slack,
            Justify::Between if kids_len > 1 => spacing += slack / (kids_len - 1),
            Justify::Start | Justify::Between => {}
        }
    }
    let mut position = (if row { cx } else { cy }) + offset;

    let indexed_kids: Enumerate<slice::Iter<'_, NodeId>> = kids.iter().enumerate();
    for (index, &kid) in indexed_kids {
        let main_size = main[index].max(0);
        if row {
            measure(arena, epoch, kid, main_size, ch);
        } else {
            measure(arena, epoch, kid, cw, main_size);
        }

        let (kid_width, kid_height) = {
            let node = arena.get(kid);
            (node.width, node.height)
        };
        let explicit = if row {
            resolve_dim(kid_height, ch)
        } else {
            resolve_dim(kid_width, cw)
        };
        let cross_size = if explicit >= 0 {
            explicit
        } else if align == Align::Stretch {
            avail_cross
        } else {
            let node = arena.get(kid);
            if row { node.mh } else { node.mw }
        };

        let mut cross_pos = if row { cy } else { cx };
        match align {
            Align::Center => cross_pos += (avail_cross - cross_size).max(0) / 2,
            Align::End => cross_pos += (avail_cross - cross_size).max(0),
            Align::Start | Align::Stretch => {}
        }

        if row {
            arrange(
                arena, epoch, kid, position, cross_pos, main_size, cross_size,
            );
        } else {
            arrange(
                arena, epoch, kid, cross_pos, position, cross_size, main_size,
            );
        }
        position += main_size + spacing;
    }
}

/// One `flex` number handles both grow (`leftover > 0`) and shrink
/// (`leftover < 0`). `trunc` (toward zero) in both directions so shares
/// never overshoot and the remainder always carries `leftover`'s sign; the
/// remainder is then handed out one cell at a time to the *earliest* flex
/// children — arbitrary, but stable, which is what stops a layout's
/// flexed columns jittering between frames with the same inputs.
pub(crate) fn distribute_flex(
    arena: &Arena,
    kids: &[NodeId],
    main: &mut [i32],
    leftover: i32,
    flex_total: u32,
) {
    let mut flexed = Vec::new();
    let mut handed = 0;
    let indexed_kids: Enumerate<slice::Iter<'_, NodeId>> = kids.iter().enumerate();
    for (index, &kid) in indexed_kids {
        let flex = arena.get(kid).flex;
        if flex == 0 {
            continue;
        }
        flexed.push(index);
        // A child's flex is at most `flex_total`, so its share never exceeds `leftover`.
        let cells = i32::try_from(i64::from(leftover) * i64::from(flex) / i64::from(flex_total))
            .unwrap_or(0);
        main[index] += cells;
        handed += cells;
    }
    let mut remainder = leftover - handed;
    let step = if remainder > 0 { 1 } else { -1 };
    let mut filled = 0;
    while filled < flexed.len() && remainder != 0 {
        main[flexed[filled]] += step;
        remainder -= step;
        filled += 1;
    }
    for &index in &flexed {
        if main[index] < 0 {
            main[index] = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::tui::arena::Arena;
    use crate::tui::layout_state::LayoutState;
    use crate::tui::tag::Tag;
    use crate::view;
    use crate::view::Border;
    use crate::view::{Justify, Layout};
    #[test]
    fn a_row_of_two_fixed_children_places_them_side_by_side() {
        let mut arena = Arena::new();
        let root = arena.create(Tag::Div);
        arena.node_mut(root).layout = Layout::Row;
        let first = arena.create(Tag::Div);
        arena.node_mut(first).width = 5;
        arena.node_mut(first).height = 3;
        let second = arena.create(Tag::Div);
        arena.node_mut(second).width = 7;
        arena.node_mut(second).height = 3;
        arena.append(root, first);
        arena.append(root, second);

        LayoutState::new().layout(&mut arena, root, 20, 10);

        assert_eq!(
            (arena.get(first).lx, arena.get(first).lw),
            (0, 5),
            "the first fixed child is placed at the left edge with its width"
        );
        assert_eq!(
            (arena.get(second).lx, arena.get(second).lw),
            (5, 7),
            "the second fixed child is placed after the first"
        );
    }

    #[test]
    fn one_flexed_child_absorbs_the_leftover_space() {
        let mut arena = Arena::new();
        let root = arena.create(Tag::Div);
        arena.node_mut(root).layout = Layout::Row;
        let fixed = arena.create(Tag::Div);
        arena.node_mut(fixed).width = 10;
        let flexed = arena.create(Tag::Div);
        arena.node_mut(flexed).flex = 1;
        arena.append(root, fixed);
        arena.append(root, flexed);

        LayoutState::new().layout(&mut arena, root, 30, 5);

        assert_eq!(arena.get(fixed).lw, 10, "the fixed child keeps its width");
        assert_eq!(
            arena.get(flexed).lw,
            20,
            "the flexed child absorbs the leftover width"
        );
    }

    #[test]
    fn justify_end_pushes_children_to_the_far_edge() {
        let mut arena = Arena::new();
        let root = arena.create(Tag::Div);
        {
            let node = arena.node_mut(root);
            node.layout = Layout::Row;
            node.justify = Justify::End;
        }
        let first = arena.create(Tag::Div);
        arena.node_mut(first).width = 4;
        arena.append(root, first);

        LayoutState::new().layout(&mut arena, root, 10, 3);

        assert_eq!(
            arena.get(first).lx,
            6,
            "justify end pushes the child to the far edge"
        );
    }

    #[test]
    fn padding_and_border_shrink_the_content_box() {
        let mut arena = Arena::new();
        let root = arena.create(Tag::Div);
        {
            let node = arena.node_mut(root);
            node.border = Border::Single;
            node.padding = view::Padding::all(1);
        }
        let child = arena.create(Tag::Div);
        arena.node_mut(child).flex = 1;
        arena.append(root, child);

        LayoutState::new().layout(&mut arena, root, 10, 10);

        // 1 cell of border + 1 cell of padding on each side.
        assert_eq!(
            (arena.get(child).lx, arena.get(child).ly),
            (2, 2),
            "padding and border place the child inside the box"
        );
        assert_eq!(
            (arena.get(child).lw, arena.get(child).lh),
            (6, 6),
            "padding and border shrink the child's box"
        );
    }

    #[test]
    fn a_hole_child_is_skipped_and_occupies_nothing() {
        let mut arena = Arena::new();
        let root = arena.create(Tag::Div);
        arena.node_mut(root).layout = Layout::Row;
        let hole = arena.create(Tag::Hole);
        let first = arena.create(Tag::Div);
        arena.node_mut(first).width = 5;
        arena.append(root, hole);
        arena.append(root, first);

        LayoutState::new().layout(&mut arena, root, 20, 5);

        assert_eq!(
            arena.get(first).lx,
            0,
            "a hole child is skipped at the start"
        ); // the hole claimed no space before it
        assert_eq!(
            (arena.get(hole).lw, arena.get(hole).lh),
            (0, 0),
            "a hole child occupies no space"
        );
    }
}

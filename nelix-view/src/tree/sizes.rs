//! How large the splits are.
//!
//! Each split has a share of the container it is in, not a number of cells, so sizes survive a
//! terminal that gets smaller and larger again. Resizing sets the shares to the sizes in cells,
//! which are shares as good as any.

use super::{Container, Content, Layout, Tree};
use crate::{ViewId, graphics::Rect};

/// The smallest that a split can be made, with its gutters or status line.
const MIN_WIDTH: u16 = 10;
const MIN_HEIGHT: u16 = 3;

/// The line between a split and the one after it in the same container.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Border {
    container: ViewId,
    /// The split left of it or above it.
    before: usize,
}

/// Divides `total` by `shares`. Everything gets its smallest size, or the same if they don't fit.
pub(super) fn distribute(total: u16, shares: &[u32], smallest: &[u16]) -> Vec<u16> {
    let len = shares.len();
    let needed: u32 = smallest.iter().map(|&size| u32::from(size)).sum();
    let fits = needed <= u32::from(total);
    let mut sizes = vec![0; len];
    let mut is_smallest = vec![false; len];
    loop {
        let rest = || (0..len).filter(|&index| !is_smallest[index]);
        let taken: u16 = (0..len)
            .filter(|&index| is_smallest[index])
            .map(|index| sizes[index])
            .sum();
        let room = u64::from(total - taken);
        let share = |index: usize| match fits {
            true => u64::from(shares[index].max(1)),
            false => 1,
        };
        let all: u64 = rest().map(share).sum();
        for index in rest().collect::<Vec<_>>() {
            sizes[index] = (room * share(index) / all) as u16;
        }
        // Rounding leaves something for the last one.
        if let Some(last) = rest().next_back() {
            let others: u16 = rest().filter(|&it| it != last).map(|it| sizes[it]).sum();
            sizes[last] = room as u16 - others;
        }
        let too_small: Vec<_> = rest()
            .filter(|&index| fits && sizes[index] < smallest[index])
            .collect();
        if too_small.is_empty() {
            return sizes;
        }
        for index in too_small {
            is_smallest[index] = true;
            sizes[index] = smallest[index];
        }
    }
}

/// Moves the border after `before` by up to `distance` cells. What is in the way gets smaller, the
/// closest first.
fn move_border(sizes: &mut [u16], smallest: &[u16], before: usize, distance: i32) -> i32 {
    let (grows, shrink): (usize, Vec<usize>) = if distance > 0 {
        (before, (before + 1..sizes.len()).collect())
    } else {
        (before + 1, (0..=before).rev().collect())
    };
    let mut left = distance.unsigned_abs() as u16;
    for index in shrink {
        let taken = left.min(sizes[index].saturating_sub(smallest[index]));
        sizes[index] -= taken;
        sizes[grows] += taken;
        left -= taken;
    }
    let moved = distance.unsigned_abs() as i32 - i32::from(left);
    moved * distance.signum()
}

impl Tree {
    fn container(&self, id: ViewId) -> Option<&Container> {
        match &self.nodes.get(id)?.content {
            Content::Container(container) => Some(container),
            Content::View(_) => None,
        }
    }

    fn area_of(&self, id: ViewId) -> Rect {
        match &self.nodes[id].content {
            Content::View(view) => view.area,
            Content::Container(container) => container.area,
        }
    }

    /// The smallest size of a node in the direction that `layout` divides.
    fn smallest(&self, id: ViewId, layout: Layout) -> u16 {
        let Some(container) = self.container(id) else {
            return match layout {
                Layout::Vertical => MIN_WIDTH,
                Layout::Horizontal => MIN_HEIGHT,
            };
        };
        let sizes = container
            .children
            .iter()
            .map(|&child| self.smallest(child, layout));
        if container.layout != layout {
            return sizes.max().unwrap_or_default();
        }
        let gaps = match layout {
            Layout::Vertical => container.children.len().saturating_sub(1) as u16,
            Layout::Horizontal => 0,
        };
        sizes.fold(gaps, u16::saturating_add)
    }

    /// The sizes of what is in a container that has `total` cells for it.
    pub(super) fn child_sizes(&self, container: ViewId, total: u16) -> Vec<u16> {
        let Some(container) = self.container(container) else {
            return Vec::new();
        };
        let children = &container.children;
        let shares: Vec<_> = children.iter().map(|&id| self.nodes[id].share).collect();
        let smallest: Vec<_> = children
            .iter()
            .map(|&id| self.smallest(id, container.layout))
            .collect();
        distribute(total, &shares, &smallest)
    }

    /// The share of a new split in a container, so that the others keep their proportions.
    pub(super) fn average_share(&self, container: ViewId) -> u32 {
        let others = self
            .container(container)
            .map_or(&[][..], |container| &container.children);
        let shares = others.iter().map(|&id| u64::from(self.nodes[id].share));
        let sum: u64 = shares.sum();
        (sum / (others.len() as u64).max(1)).max(1) as u32
    }

    /// Applies `change` to the sizes in a container. Returns whether they are different now.
    fn change_sizes(&mut self, id: ViewId, change: impl FnOnce(&mut [u16], &[u16])) -> bool {
        let Some(container) = self.container(id) else {
            return false;
        };
        let children = container.children.clone();
        let layout = container.layout;
        let old: Vec<_> = children
            .iter()
            .map(|&child| match layout {
                Layout::Vertical => self.area_of(child).width,
                Layout::Horizontal => self.area_of(child).height,
            })
            .collect();
        let smallest: Vec<_> = children
            .iter()
            .map(|&child| self.smallest(child, layout))
            .collect();
        let mut sizes = old.clone();
        change(&mut sizes, &smallest);
        if sizes == old {
            return false;
        }
        for (child, size) in children.into_iter().zip(sizes) {
            self.nodes[child].share = u32::from(size).max(1);
        }
        self.recalculate();
        true
    }

    /// Makes the focused split larger by `cells`, or smaller if that is negative. `Vertical`
    /// means its width and `Horizontal` its height. Returns whether anything changed.
    pub fn resize_focused(&mut self, layout: Layout, cells: i32) -> bool {
        let mut child = self.focus;
        let (container, index) = loop {
            let parent = self.nodes[child].parent;
            if parent == child {
                return false;
            }
            if let Some(container) = self.container(parent)
                && container.layout == layout
                && container.children.len() > 1
                && let Some(index) = container.children.iter().position(|&it| it == child)
            {
                break (parent, index);
            }
            child = parent;
        };
        self.change_sizes(container, |sizes, smallest| {
            let has_next = index + 1 < sizes.len();
            if cells > 0 {
                let mut moved = 0;
                if has_next {
                    moved = move_border(sizes, smallest, index, cells);
                }
                if index > 0 && moved < cells {
                    move_border(sizes, smallest, index - 1, moved - cells);
                }
            } else {
                // Its neighbors keep their sizes, except the one that gets the room.
                let cells = cells.max(-i32::from(sizes[index].saturating_sub(smallest[index])));
                match has_next {
                    true => move_border(sizes, smallest, index, cells),
                    false => move_border(sizes, smallest, index - 1, -cells),
                };
            }
        })
    }

    /// Makes all splits in a row or column the same size again.
    pub fn equalize(&mut self) {
        for node in self.nodes.values_mut() {
            node.share = 1;
        }
        self.recalculate();
    }

    /// The border between two splits at a place on the screen. Between splits that are above each
    /// other, that is the status line of the upper one.
    pub fn border_at(&self, column: u16, row: u16) -> Option<Border> {
        self.nodes.iter().find_map(|(id, node)| {
            let Content::Container(container) = &node.content else {
                return None;
            };
            let area = container.area;
            let is_inside = (area.left()..area.right()).contains(&column)
                && (area.top()..area.bottom()).contains(&row);
            if !is_inside {
                return None;
            }
            let (_, not_last) = container.children.split_last()?;
            let before = not_last.iter().position(|&child| {
                let child = self.area_of(child);
                match container.layout {
                    Layout::Vertical => column == child.right(),
                    Layout::Horizontal => row + 1 == child.bottom(),
                }
            })?;
            Some(Border {
                container: id,
                before,
            })
        })
    }

    /// Moves a border to a place on the screen, as far as the splits allow. Returns whether it
    /// moved.
    pub fn drag_border(&mut self, border: Border, column: u16, row: u16) -> bool {
        let Some(container) = self.container(border.container) else {
            return false;
        };
        // The splits may be others by now.
        let Some(&before) = container.children.get(border.before) else {
            return false;
        };
        if border.before + 1 >= container.children.len() {
            return false;
        }
        let area = self.area_of(before);
        let distance = match container.layout {
            Layout::Vertical => i32::from(column) - i32::from(area.right()),
            Layout::Horizontal => i32::from(row) + 1 - i32::from(area.bottom()),
        };
        if distance == 0 {
            return false;
        }
        self.change_sizes(border.container, |sizes, smallest| {
            move_border(sizes, smallest, border.before, distance);
        })
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::{DocumentId, View, editor::GutterConfig, tree::Direction};

    fn view() -> View {
        View::new(DocumentId::default(), GutterConfig::default())
    }

    /// Splits next to each other, the last one with the focus.
    fn row(count: usize) -> Tree {
        let mut tree = Tree::new(Rect::new(0, 0, 122, 40));
        for _ in 0..count {
            tree.split(view(), Layout::Vertical);
        }
        tree
    }

    fn widths(tree: &Tree) -> Vec<u16> {
        tree.traverse().map(|(_, view)| view.area.width).collect()
    }

    fn heights(tree: &Tree) -> Vec<u16> {
        tree.traverse().map(|(_, view)| view.area.height).collect()
    }

    #[test]
    fn sizes_add_up() {
        assert_eq!(distribute(100, &[1, 1, 1], &[10; 3]), [33, 33, 34]);
        assert_eq!(distribute(80, &[29, 51], &[10; 2]), [29, 51]);
        // Too small ones take from the rest.
        assert_eq!(distribute(40, &[90, 1, 9], &[10; 3]), [20, 10, 10]);
        // Without enough room, sizes don't matter.
        assert_eq!(distribute(20, &[90, 1, 9], &[10; 3]), [6, 6, 8]);
        assert_eq!(distribute(0, &[1, 1], &[10; 2]), [0, 0]);
    }

    #[test]
    fn a_split_gets_wider_and_narrower() {
        let mut tree = row(3);
        assert_eq!(widths(&tree), [40, 40, 40]);
        // The last split takes from the one before it.
        assert!(tree.resize_focused(Layout::Vertical, 5));
        assert_eq!(widths(&tree), [40, 35, 45]);
        assert!(tree.resize_focused(Layout::Vertical, -10));
        assert_eq!(widths(&tree), [40, 45, 35]);
        assert!(tree.resize_focused(Layout::Vertical, 1000));
        assert_eq!(widths(&tree), [10, 10, 100]);
        assert!(!tree.resize_focused(Layout::Vertical, 1));
        assert!(!tree.resize_focused(Layout::Horizontal, 1), "nothing above");

        tree.equalize();
        assert_eq!(widths(&tree), [40, 40, 40]);
    }

    #[test]
    fn a_split_in_the_middle_takes_from_the_right_first() {
        let mut tree = row(3);
        tree.focus = tree.prev();
        tree.resize_focused(Layout::Vertical, 35);
        assert_eq!(widths(&tree), [35, 75, 10]);
        tree.resize_focused(Layout::Vertical, -5);
        assert_eq!(widths(&tree), [35, 70, 15]);
    }

    #[test]
    fn sizes_survive_a_smaller_terminal() {
        let mut tree = row(2);
        let before = widths(&tree);
        tree.resize_focused(Layout::Vertical, 20);
        let resized = widths(&tree);
        assert_eq!(resized, [before[0] - 20, before[1] + 20]);
        tree.resize(Rect::new(0, 0, 30, 40));
        tree.resize(Rect::new(0, 0, 122, 40));
        assert_eq!(widths(&tree), resized);
    }

    #[test]
    fn a_new_split_keeps_the_proportions_of_the_others() {
        let mut tree = row(2);
        tree.resize_focused(Layout::Vertical, 20);
        tree.split(view(), Layout::Vertical);
        assert_eq!(widths(&tree), [27, 53, 40]);
        // Dividing one in the other direction doesn't change its width.
        tree.split(view(), Layout::Horizontal);
        assert_eq!(widths(&tree), [27, 53, 40, 40]);
        tree.remove(tree.focus);
        assert_eq!(widths(&tree), [27, 53, 40]);
    }

    #[test]
    fn a_split_inside_others_resizes_what_is_around_it() {
        let mut tree = row(2);
        tree.split(view(), Layout::Horizontal);
        assert_eq!(heights(&tree), [40, 20, 20]);
        tree.resize_focused(Layout::Horizontal, 5);
        assert_eq!(heights(&tree), [40, 15, 25]);
        let before = widths(&tree);
        tree.resize_focused(Layout::Vertical, 5);
        assert_eq!(widths(&tree), [before[0] - 5, before[1] + 5, before[2] + 5]);
    }

    #[test]
    fn borders_can_be_dragged() {
        let mut tree = row(2);
        tree.split(view(), Layout::Horizontal);
        let left = tree.traverse().next().unwrap().1.area;
        assert_eq!(tree.border_at(left.right() - 1, 3), None);
        let border = tree.border_at(left.right(), 3).unwrap();
        assert!(tree.drag_border(border, 30, 3));
        assert_eq!(widths(&tree)[0], 30);
        assert!(!tree.drag_border(border, 30, 9));
        tree.drag_border(border, 0, 0);
        assert_eq!(widths(&tree)[0], 10);

        assert_eq!(tree.border_at(50, 18), None);
        let border = tree.border_at(50, 19).unwrap();
        tree.drag_border(border, 50, 9);
        assert_eq!(heights(&tree), [40, 10, 30]);
        assert_eq!(tree.border_at(50, 39), None, "the last status line");
    }

    #[test]
    fn swapped_splits_keep_the_sizes_in_place() {
        let mut tree = row(2);
        tree.resize_focused(Layout::Vertical, 20);
        let before = widths(&tree);
        tree.swap_split_in_direction(Direction::Left);
        assert_eq!(widths(&tree), before);
        tree.recalculate();
        assert_eq!(widths(&tree), before);
    }
}

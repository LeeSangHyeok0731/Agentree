//! 나무 보기의 배치: 부모를 위에, 자식을 아래에 두고 가로 위치를 정한다. 단위는 터미널 칸.

/// 형제 상자 사이의 빈칸.
const GAP: i32 = 2;
/// 세션 나무 사이의 빈칸.
const ROOT_GAP: i32 = 4;

/// 상자 하나의 자리.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    /// 연결선이 닿는 가운데 칸
    pub center: i32,
    pub width: i32,
    /// 깊이. 세션은 0
    pub level: usize,
}

impl Placed {
    pub fn left(self) -> i32 {
        self.center - self.width / 2
    }

    /// 상자 바로 오른쪽 칸
    pub fn right(self) -> i32 {
        self.left() + self.width
    }
}

#[derive(Debug, Default)]
pub struct Layout {
    /// 입력과 같은 순서
    pub boxes: Vec<Placed>,
    /// 노드별 자식 번호(왼쪽부터)
    pub children: Vec<Vec<usize>>,
    pub width: i32,
    pub levels: usize,
}

/// 전위 순회로 늘어놓은 노드들을 배치한다. `nodes`는 (부모 번호, 상자 폭)이고 부모는 자식보다 앞에 있다.
///
/// 하위 나무마다 깊이별 좌우 윤곽을 구해, 형제끼리 모든 깊이에서 `GAP`이 남을 때까지만 붙인다.
pub fn layout(nodes: &[(Option<usize>, i32)]) -> Layout {
    let mut children = vec![Vec::new(); nodes.len()];
    for (i, (parent, _)) in nodes.iter().enumerate() {
        if let Some(p) = parent {
            children[*p].push(i);
        }
    }

    // 자식이 항상 뒤에 있으므로 거꾸로 훑으면 자식의 윤곽이 먼저 정해진다
    let mut offset = vec![0; nodes.len()]; // 부모 가운데에서 떨어진 거리
    let mut outline: Vec<Vec<(i32, i32)>> = vec![Vec::new(); nodes.len()]; // 자기 가운데 기준
    for i in (0..nodes.len()).rev() {
        let width = nodes[i].1;
        let mut below: Vec<(i32, i32)> = Vec::new();
        for &k in &children[i] {
            let child = std::mem::take(&mut outline[k]);
            let at = below
                .iter()
                .zip(&child)
                .map(|(b, c)| b.1 + GAP - c.0)
                .max()
                .unwrap_or(0);
            offset[k] = at;
            for (level, (l, r)) in child.into_iter().enumerate() {
                match below.get_mut(level) {
                    Some(b) => b.1 = r + at,
                    None => below.push((l + at, r + at)),
                }
            }
        }
        let last = children[i].last().map_or(0, |&k| offset[k]);
        let mid = last / 2; // 첫 자식은 0에 있다
        for &k in &children[i] {
            offset[k] -= mid;
        }
        let left = -(width / 2);
        outline[i].push((left, left + width));
        outline[i].extend(below.iter().map(|(l, r)| (l - mid, r - mid)));
    }

    let mut out = Layout::default();
    for (i, &(parent, width)) in nodes.iter().enumerate() {
        let placed = if let Some(p) = parent {
            Placed {
                center: out.boxes[p].center + offset[i],
                width,
                level: out.boxes[p].level + 1,
            }
        } else {
            let start = if i == 0 { 0 } else { out.width + ROOT_GAP };
            let left = outline[i].iter().map(|o| o.0).min().unwrap_or(0);
            let right = outline[i].iter().map(|o| o.1).max().unwrap_or(0);
            out.width = start + right - left;
            Placed {
                center: start - left,
                width,
                level: 0,
            }
        };
        out.levels = out.levels.max(placed.level + 1);
        out.boxes.push(placed);
    }
    out.children = children;
    out
}

/// 상자의 [start, end) 구간이 보이도록 스크롤 위치를 고친다. 이미 다 보이면 그대로 둔다.
/// `center`면 상자를 창 가운데로, 아니면 필요한 만큼만 옮긴다.
pub fn reveal(prev: i32, (start, end): (i32, i32), len: i32, view: i32, center: bool) -> i32 {
    let visible = start >= prev && end <= prev + view;
    let next = if visible {
        prev
    } else if center {
        i32::midpoint(start, end) - view / 2
    } else if start < prev {
        start
    } else {
        // 창이 상자보다 작으면 상자의 앞부분을 보인다
        (end - view).min(start)
    };
    next.clamp(0, (len - view).max(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parent_sits_above_the_middle_of_its_children() {
        // 0 ─ 1, 2, 3
        let l = layout(&[(None, 10), (Some(0), 10), (Some(0), 10), (Some(0), 10)]);
        let lefts: Vec<i32> = l.boxes.iter().map(|b| b.left()).collect();
        assert_eq!(lefts, [12, 0, 12, 24]);
        assert_eq!((l.width, l.levels), (34, 2));
        assert_eq!(l.children[0], [1, 2, 3]);
    }

    #[test]
    fn only_child_is_right_below_its_parent() {
        let l = layout(&[(None, 9), (Some(0), 20), (Some(1), 12)]);
        assert!(l.boxes.iter().all(|b| b.center == l.boxes[0].center));
        assert_eq!(l.boxes[1].left(), 0);
        assert_eq!(l.width, 20);
        assert_eq!(l.levels, 3);
    }

    #[test]
    fn boxes_on_one_level_never_overlap_and_stay_inside() {
        // 왼쪽 가지는 깊고 넓게, 가운데는 얕게, 오른쪽은 깊게
        let nodes = [
            (None, 12),
            (Some(0), 14),
            (Some(1), 24),
            (Some(1), 11),
            (Some(1), 24),
            (Some(0), 12),
            (Some(0), 13),
            (Some(6), 24),
            (Some(7), 24),
            (Some(7), 24),
            (None, 24),
            (None, 12),
            (Some(11), 24),
            (Some(11), 24),
        ];
        let l = layout(&nodes);
        for level in 0..l.levels {
            let row: Vec<&Placed> = l.boxes.iter().filter(|b| b.level == level).collect();
            for pair in row.windows(2) {
                assert!(pair[0].right() + GAP <= pair[1].left(), "{pair:?}");
            }
        }
        assert_eq!(l.boxes.iter().map(|b| b.left()).min(), Some(0));
        assert_eq!(l.boxes.iter().map(|b| b.right()).max(), Some(l.width));
    }

    #[test]
    fn sessions_do_not_share_columns() {
        // 자식이 넓은 세션 옆에 혼자인 세션
        let l = layout(&[(None, 10), (Some(0), 20), (Some(0), 20), (None, 10)]);
        assert_eq!(l.boxes[3].left(), l.boxes[2].right() + ROOT_GAP);
    }

    #[test]
    fn nothing_to_place() {
        let l = layout(&[]);
        assert!(l.boxes.is_empty());
        assert_eq!((l.width, l.levels), (0, 0));
    }

    #[test]
    fn reveal_moves_only_when_the_box_is_cut() {
        assert_eq!(reveal(5, (6, 10), 100, 20, true), 5);
        assert_eq!(reveal(5, (30, 40), 100, 20, true), 25);
        assert_eq!(reveal(5, (30, 40), 100, 20, false), 20);
        assert_eq!(reveal(50, (30, 40), 100, 20, false), 30);
        // 끝을 넘지 않는다
        assert_eq!(reveal(0, (90, 100), 100, 20, true), 80);
        assert_eq!(reveal(9, (0, 10), 10, 20, true), 0);
        // 창이 상자보다 작다
        assert_eq!(reveal(0, (30, 40), 100, 4, false), 30);
    }
}

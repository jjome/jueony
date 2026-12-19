//! 그리기 개체 넣기의 도형 모음과, 마우스가 지난 자리를 곡선·자유선으로 다듬는 계산.
//!
//! Every outline here is Jueony's own geometry on a 1000 × 1000 box; it is stored in the document
//! as an ordinary 다각형.

type Outline = Vec<(f64, f64)>;

/// The groups of the palette and the shapes in each.
pub(crate) const GROUPS: [(&str, &[&str]); 5] = [
    ("기본 도형", &["이등변 삼각형", "직각 삼각형", "평행 사변형", "사다리꼴", "마름모", "오각형", "육각형", "팔각형", "십자형", "ㄴ자 도형",
        "반원", "사분원", "하트", "번개", "초승달", "구름", "물방울", "모서리 접힌 종이"]),
    ("블록 화살표", &["오른쪽 화살표", "왼쪽 화살표", "위쪽 화살표", "아래쪽 화살표", "왼쪽/오른쪽 화살표", "위쪽/아래쪽 화살표", "네 방향 화살표",
        "굽은 화살표", "갈매기 화살표", "오각형 화살표", "홈 있는 화살표"]),
    ("별 및 현수막", &["별: 4점", "별: 5점", "별: 6점", "별: 8점", "별: 12점", "별: 24점", "폭발", "물결", "리본"]),
    ("순서도", &["처리", "판단", "자료", "문서", "단말", "준비", "수동 입력", "수동 연산", "연결자", "다른 쪽 연결자", "카드", "지연", "저장 데이터", "화면 표시"]),
    ("설명선", &["사각형 설명선", "모서리가 둥근 설명선", "타원형 설명선", "구름 설명선"]),
];

fn arc(points: &mut Outline, (cx, cy): (f64, f64), (rx, ry): (f64, f64), from: f64, to: f64, steps: usize) {
    for step in 0..=steps {
        let (sin, cos) = (from + (to - from) * step as f64 / steps as f64).to_radians().sin_cos();
        points.push((cx + rx * cos, cy + ry * sin));
    }
}

fn regular(sides: usize, from: f64) -> Outline {
    (0..sides).map(|side| {
        let (sin, cos) = (from + 360.0 * side as f64 / sides as f64).to_radians().sin_cos();
        (500.0 + 500.0 * cos, 500.0 + 500.0 * sin)
    }).collect()
}

fn star(tips: usize, inner: f64) -> Outline {
    (0..tips * 2).map(|index| {
        let radius = if index % 2 == 0 { 500.0 } else { 500.0 * inner };
        let (sin, cos) = (-90.0 + 180.0 * index as f64 / tips as f64).to_radians().sin_cos();
        (500.0 + radius * cos, 500.0 + radius * sin)
    }).collect()
}

fn round_box((left, top, right, bottom): (f64, f64, f64, f64), radius: f64) -> Outline {
    let mut points = Outline::new();
    arc(&mut points, (right - radius, top + radius), (radius, radius), -90.0, 0.0, 8);
    arc(&mut points, (right - radius, bottom - radius), (radius, radius), 0.0, 90.0, 8);
    arc(&mut points, (left + radius, bottom - radius), (radius, radius), 90.0, 180.0, 8);
    arc(&mut points, (left + radius, top + radius), (radius, radius), 180.0, 270.0, 8);
    points
}

/// A ring of bumps inside a box `height` tall; `gap` leaves out the bump at the lower left for a tail.
fn cloud(height: f64) -> Outline {
    let mut points = Outline::new();
    const BUMPS: usize = 10;
    let place = |angle: f64| {
        let (sin, cos) = angle.to_radians().sin_cos();
        (500.0 + 400.0 * cos, height / 2.0 + (height / 2.0 - 100.0) * sin)
    };
    for bump in 0..BUMPS {
        let (from, to) = (place(360.0 * bump as f64 / BUMPS as f64), place(360.0 * (bump + 1) as f64 / BUMPS as f64));
        let (mx, my) = ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
        let radius = ((to.0 - from.0).powi(2) + (to.1 - from.1).powi(2)).sqrt() / 2.0;
        let start = (from.1 - my).atan2(from.0 - mx).to_degrees();
        arc(&mut points, (mx, my), (radius, radius), start, start + 180.0, 8);
    }
    points
}

fn heart() -> Outline {
    (0..64).map(|step| {
        let t = f64::from(step) * std::f64::consts::TAU / 64.0;
        let x = 16.0 * t.sin().powi(3);
        let y = 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
        (500.0 + x * 500.0 / 16.0, (12.0 - y) * 1000.0 / 29.0)
    }).collect()
}

fn wave(points: &mut Outline, from: (f64, f64), to: f64, height: f64) {
    for step in 0..=24 {
        let part = f64::from(step) / 24.0;
        points.push((from.0 + (to - from.0) * part, from.1 + height * (part * std::f64::consts::TAU).sin()));
    }
}

/// The closed outline of the shape `name`, filling a 1000 × 1000 box.
pub(crate) fn outline(name: &str) -> Outline {
    let mut p = Outline::new();
    match name {
        "이등변 삼각형" => p.extend([(500.0, 0.0), (1000.0, 1000.0), (0.0, 1000.0)]),
        "직각 삼각형" => p.extend([(0.0, 0.0), (1000.0, 1000.0), (0.0, 1000.0)]),
        "평행 사변형" | "자료" => p.extend([(200.0, 0.0), (1000.0, 0.0), (800.0, 1000.0), (0.0, 1000.0)]),
        "사다리꼴" => p.extend([(220.0, 0.0), (780.0, 0.0), (1000.0, 1000.0), (0.0, 1000.0)]),
        "마름모" | "판단" => p.extend([(500.0, 0.0), (1000.0, 500.0), (500.0, 1000.0), (0.0, 500.0)]),
        "오각형" => p = regular(5, -90.0),
        "육각형" | "준비" => p.extend([(200.0, 0.0), (800.0, 0.0), (1000.0, 500.0), (800.0, 1000.0), (200.0, 1000.0), (0.0, 500.0)]),
        "팔각형" => p.extend([(290.0, 0.0), (710.0, 0.0), (1000.0, 290.0), (1000.0, 710.0), (710.0, 1000.0), (290.0, 1000.0), (0.0, 710.0), (0.0, 290.0)]),
        "십자형" => p.extend([(330.0, 0.0), (670.0, 0.0), (670.0, 330.0), (1000.0, 330.0), (1000.0, 670.0), (670.0, 670.0),
            (670.0, 1000.0), (330.0, 1000.0), (330.0, 670.0), (0.0, 670.0), (0.0, 330.0), (330.0, 330.0)]),
        "ㄴ자 도형" => p.extend([(0.0, 0.0), (400.0, 0.0), (400.0, 600.0), (1000.0, 600.0), (1000.0, 1000.0), (0.0, 1000.0)]),
        "반원" => arc(&mut p, (500.0, 1000.0), (500.0, 1000.0), 180.0, 360.0, 32),
        "사분원" => {
            p.push((0.0, 1000.0));
            arc(&mut p, (0.0, 1000.0), (1000.0, 1000.0), -90.0, 0.0, 24);
        }
        "하트" => p = heart(),
        "번개" => p.extend([(390.0, 0.0), (600.0, 280.0), (520.0, 320.0), (760.0, 550.0), (660.0, 600.0), (1000.0, 1000.0),
            (460.0, 690.0), (560.0, 630.0), (230.0, 450.0), (350.0, 390.0), (0.0, 180.0)]),
        "초승달" => {
            arc(&mut p, (1000.0, 500.0), (1000.0, 500.0), 270.0, 90.0, 32);
            arc(&mut p, (1000.0, 500.0), (500.0, 500.0), 90.0, 270.0, 32);
        }
        "구름" => p = cloud(1000.0),
        "물방울" => {
            p.push((500.0, 0.0));
            arc(&mut p, (500.0, 640.0), (400.0, 360.0), -35.0, 215.0, 40);
        }
        "모서리 접힌 종이" => p.extend([(0.0, 0.0), (1000.0, 0.0), (1000.0, 780.0), (780.0, 1000.0), (820.0, 820.0), (1000.0, 780.0), (780.0, 1000.0), (0.0, 1000.0)]),
        "오른쪽 화살표" => p.extend([(0.0, 250.0), (600.0, 250.0), (600.0, 0.0), (1000.0, 500.0), (600.0, 1000.0), (600.0, 750.0), (0.0, 750.0)]),
        "왼쪽 화살표" => p.extend([(1000.0, 250.0), (400.0, 250.0), (400.0, 0.0), (0.0, 500.0), (400.0, 1000.0), (400.0, 750.0), (1000.0, 750.0)]),
        "위쪽 화살표" => p.extend([(250.0, 1000.0), (250.0, 400.0), (0.0, 400.0), (500.0, 0.0), (1000.0, 400.0), (750.0, 400.0), (750.0, 1000.0)]),
        "아래쪽 화살표" => p.extend([(250.0, 0.0), (250.0, 600.0), (0.0, 600.0), (500.0, 1000.0), (1000.0, 600.0), (750.0, 600.0), (750.0, 0.0)]),
        "왼쪽/오른쪽 화살표" => p.extend([(0.0, 500.0), (250.0, 0.0), (250.0, 250.0), (750.0, 250.0), (750.0, 0.0), (1000.0, 500.0),
            (750.0, 1000.0), (750.0, 750.0), (250.0, 750.0), (250.0, 1000.0)]),
        "위쪽/아래쪽 화살표" => p.extend([(500.0, 0.0), (1000.0, 250.0), (750.0, 250.0), (750.0, 750.0), (1000.0, 750.0), (500.0, 1000.0),
            (0.0, 750.0), (250.0, 750.0), (250.0, 250.0), (0.0, 250.0)]),
        "네 방향 화살표" => {
            let side = [(500.0, 0.0), (680.0, 200.0), (580.0, 200.0), (580.0, 420.0)];
            for turn in 0..4 {
                p.extend(side.iter().map(|&(x, y)| {
                    let (mut x, mut y) = (x - 500.0, y - 500.0);
                    for _ in 0..turn {
                        (x, y) = (-y, x);
                    }
                    (x + 500.0, y + 500.0)
                }));
            }
        }
        "굽은 화살표" => {
            p.push((0.0, 1000.0));
            arc(&mut p, (480.0, 560.0), (480.0, 400.0), 180.0, 270.0, 12);
            p.extend([(680.0, 160.0), (680.0, 0.0), (1000.0, 290.0), (680.0, 580.0), (680.0, 420.0)]);
            arc(&mut p, (480.0, 600.0), (220.0, 180.0), 270.0, 180.0, 12);
            p.push((260.0, 1000.0));
        }
        "갈매기 화살표" => p.extend([(0.0, 0.0), (650.0, 0.0), (1000.0, 500.0), (650.0, 1000.0), (0.0, 1000.0), (350.0, 500.0)]),
        "오각형 화살표" => p.extend([(0.0, 0.0), (650.0, 0.0), (1000.0, 500.0), (650.0, 1000.0), (0.0, 1000.0)]),
        "홈 있는 화살표" => p.extend([(0.0, 250.0), (600.0, 250.0), (600.0, 0.0), (1000.0, 500.0), (600.0, 1000.0), (600.0, 750.0), (0.0, 750.0), (200.0, 500.0)]),
        "별: 4점" => p = star(4, 0.38),
        "별: 5점" => p = star(5, 0.382),
        "별: 6점" => p = star(6, 0.577),
        "별: 8점" => p = star(8, 0.75),
        "별: 12점" => p = star(12, 0.75),
        "별: 24점" => p = star(24, 0.75),
        "폭발" => p.extend([(500.0, 260.0), (670.0, 0.0), (660.0, 240.0), (870.0, 170.0), (790.0, 340.0), (1000.0, 380.0), (830.0, 510.0),
            (990.0, 640.0), (770.0, 630.0), (840.0, 830.0), (640.0, 700.0), (610.0, 1000.0), (470.0, 730.0), (340.0, 920.0), (320.0, 700.0),
            (70.0, 780.0), (220.0, 580.0), (0.0, 470.0), (230.0, 400.0), (40.0, 130.0), (350.0, 300.0), (390.0, 110.0)]),
        "물결" => {
            wave(&mut p, (0.0, 130.0), 1000.0, 130.0);
            wave(&mut p, (1000.0, 870.0), 0.0, -130.0);
        }
        "리본" => p.extend([(0.0, 0.0), (1000.0, 0.0), (880.0, 500.0), (1000.0, 1000.0), (0.0, 1000.0), (120.0, 500.0)]),
        "처리" => p.extend([(0.0, 0.0), (1000.0, 0.0), (1000.0, 1000.0), (0.0, 1000.0)]),
        "문서" => {
            p.extend([(0.0, 0.0), (1000.0, 0.0)]);
            wave(&mut p, (1000.0, 880.0), 0.0, -120.0);
        }
        "단말" => {
            arc(&mut p, (750.0, 500.0), (250.0, 500.0), -90.0, 90.0, 16);
            arc(&mut p, (250.0, 500.0), (250.0, 500.0), 90.0, 270.0, 16);
        }
        "수동 입력" => p.extend([(0.0, 220.0), (1000.0, 0.0), (1000.0, 1000.0), (0.0, 1000.0)]),
        "수동 연산" => p.extend([(0.0, 0.0), (1000.0, 0.0), (800.0, 1000.0), (200.0, 1000.0)]),
        "연결자" => p = regular(64, -90.0),
        "다른 쪽 연결자" => p.extend([(0.0, 0.0), (1000.0, 0.0), (1000.0, 700.0), (500.0, 1000.0), (0.0, 700.0)]),
        "카드" => p.extend([(220.0, 0.0), (1000.0, 0.0), (1000.0, 1000.0), (0.0, 1000.0), (0.0, 220.0)]),
        "지연" => {
            p.extend([(0.0, 1000.0), (0.0, 0.0)]);
            arc(&mut p, (500.0, 500.0), (500.0, 500.0), -90.0, 90.0, 24);
        }
        "저장 데이터" => {
            arc(&mut p, (170.0, 500.0), (170.0, 500.0), 90.0, 270.0, 16);
            arc(&mut p, (1000.0, 500.0), (170.0, 500.0), 270.0, 90.0, 16);
        }
        "화면 표시" => {
            p.extend([(0.0, 500.0), (180.0, 0.0)]);
            arc(&mut p, (820.0, 500.0), (180.0, 500.0), -90.0, 90.0, 16);
            p.push((180.0, 1000.0));
        }
        "사각형 설명선" => p.extend([(0.0, 0.0), (1000.0, 0.0), (1000.0, 750.0), (420.0, 750.0), (250.0, 1000.0), (170.0, 750.0), (0.0, 750.0)]),
        "모서리가 둥근 설명선" => {
            let mut points = round_box((0.0, 0.0, 1000.0, 750.0), 120.0);
            // The tail leaves the lower edge between its two corners.
            points.splice(18..18, [(420.0, 750.0), (250.0, 1000.0), (170.0, 750.0)]);
            p = points;
        }
        "타원형 설명선" => {
            arc(&mut p, (500.0, 390.0), (500.0, 390.0), -230.0, 110.0, 48);
            p.push((230.0, 1000.0));
        }
        "구름 설명선" => {
            let mut points = cloud(800.0);
            let low = points.iter().enumerate().filter(|(_, point)| point.0 < 400.0).max_by(|a, b| a.1.1.total_cmp(&b.1.1)).map_or(0, |(index, _)| index);
            points.insert(low + 1, (200.0, 1000.0));
            p = points;
        }
        _ => p.extend([(0.0, 0.0), (1000.0, 0.0), (1000.0, 1000.0), (0.0, 1000.0)]),
    }
    fit(p)
}

/// The points stretched to fill the 1000 × 1000 box exactly.
fn fit(points: Outline) -> Outline {
    let edge = |pick: fn(&(f64, f64)) -> f64| {
        let low = points.iter().map(pick).fold(f64::MAX, f64::min);
        let high = points.iter().map(pick).fold(f64::MIN, f64::max);
        (low, (high - low).max(1.0))
    };
    let ((left, width), (top, height)) = (edge(|point| point.0), edge(|point| point.1));
    points.into_iter().map(|(x, y)| ((x - left) * 1000.0 / width, (y - top) * 1000.0 / height)).collect()
}

/// The shape in the box between two corners.
pub(crate) fn placed(name: &str, from: (f64, f64), to: (f64, f64)) -> Outline {
    let (left, top) = (from.0.min(to.0), from.1.min(to.1));
    let (width, height) = ((from.0 - to.0).abs(), (from.1 - to.1).abs());
    outline(name).into_iter().map(|(x, y)| (left + x * width / 1000.0, top + y * height / 1000.0)).collect()
}

/// A smooth line through the clicked points (곡선), as points close enough to join by lines.
pub(crate) fn smooth(points: &[(f64, f64)], closed: bool) -> Outline {
    let count = points.len();
    if count < 3 {
        return points.to_vec();
    }
    let at = |index: isize| {
        if closed {
            points[index.rem_euclid(count as isize) as usize]
        } else {
            points[index.clamp(0, count as isize - 1) as usize]
        }
    };
    let spans = if closed { count } else { count - 1 };
    let steps = (900 / spans).clamp(3, 12);
    let mut line = vec![points[0]];
    for span in 0..spans as isize {
        let (a, b, c, d) = (at(span - 1), at(span), at(span + 1), at(span + 2));
        for step in 1..=steps {
            let t = step as f64 / steps as f64;
            let blend = |a: f64, b: f64, c: f64, d: f64| 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                + (3.0 * b - a - 3.0 * c + d) * t * t * t);
            line.push((blend(a.0, b.0, c.0, d.0), blend(a.1, b.1, c.1, d.1)));
        }
    }
    line
}

/// A free line without the points that change nothing by more than `tolerance`.
pub(crate) fn simplify(points: &[(f64, f64)], tolerance: f64) -> Outline {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[points.len() - 1] = true;
    let mut spans = vec![(0, points.len() - 1)];
    while let Some((from, to)) = spans.pop() {
        let (a, b) = (points[from], points[to]);
        let length = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let far = (from + 1..to).map(|index| {
            let p = points[index];
            let away = if length < 1e-6 {
                ((p.0 - a.0).powi(2) + (p.1 - a.1).powi(2)).sqrt()
            } else {
                ((b.0 - a.0) * (a.1 - p.1) - (a.0 - p.0) * (b.1 - a.1)).abs() / length
            };
            (index, away)
        }).max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((index, _)) = far.filter(|(_, away)| *away > tolerance) {
            keep[index] = true;
            spans.extend([(from, index), (index, to)]);
        }
    }
    points.iter().zip(keep).filter(|(_, keep)| *keep).map(|(point, _)| *point).collect()
}

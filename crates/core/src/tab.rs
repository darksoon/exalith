//! Liest die geöffnete Währungstruhe von einem Bildschirmfoto ab: jede Währung hat dort ihren festen Platz.
//!
//! GGG erlaubt Apps, Bildschirm, Zwischenablage und Log auszuwerten, wenn der Spieler davon weiß.
//! Das Bild bleibt im Arbeitsspeicher. Was nicht sicher lesbar ist, gilt als unklar und nie als Zahl.

use std::sync::LazyLock;

/// Maße gelten für 2160 Bildzeilen, das Spiel rechnet seine Oberfläche nach der Höhe um.
const HEIGHT: f64 = 2160.0;

/// Mitte jedes Platzes, gemessen von einer festen Ecke der Truhe, und was dort liegt.
const SLOTS: [(f64, f64, &str); 37] = [
    (127.0, 243.0, "Orb of Transmutation"),
    (248.0, 243.0, "Greater Orb of Transmutation"),
    (370.0, 243.0, "Perfect Orb of Transmutation"),
    (127.0, 378.0, "Orb of Augmentation"),
    (248.0, 378.0, "Greater Orb of Augmentation"),
    (370.0, 378.0, "Perfect Orb of Augmentation"),
    (127.0, 513.0, "Regal Orb"),
    (248.0, 513.0, "Greater Regal Orb"),
    (370.0, 513.0, "Perfect Regal Orb"),
    (127.0, 648.0, "Exalted Orb"),
    (248.0, 648.0, "Greater Exalted Orb"),
    (370.0, 648.0, "Perfect Exalted Orb"),
    (127.0, 783.0, "Chaos Orb"),
    (248.0, 783.0, "Greater Chaos Orb"),
    (370.0, 783.0, "Perfect Chaos Orb"),
    (532.0, 243.0, "Orb of Alchemy"),
    (667.0, 243.0, "Vaal Orb"),
    (802.0, 243.0, "Orb of Annulment"),
    (532.0, 378.0, "Orb of Chance"),
    (667.0, 378.0, "Fracturing Orb"),
    (802.0, 378.0, "Divine Orb"),
    (600.0, 513.0, "Mirror of Kalandra"),
    (735.0, 513.0, "Hinekora's Lock"),
    (964.0, 243.0, "Lesser Jeweller's Orb"),
    (1085.0, 243.0, "Greater Jeweller's Orb"),
    (1207.0, 243.0, "Perfect Jeweller's Orb"),
    (1207.0, 378.0, "Artificer's Orb"),
    (937.0, 553.0, "Arcanist's Etcher"),
    (1072.0, 553.0, "Armourer's Scrap"),
    (1207.0, 553.0, "Blacksmith's Whetstone"),
    (1072.0, 688.0, "Glassblower's Bauble"),
    (1207.0, 688.0, "Gemcutter's Prism"),
    (1207.0, 864.0, "Scroll of Wisdom"),
    (464.0, 1040.0, "Transmutation Shard"),
    (599.0, 1040.0, "Regal Shard"),
    (734.0, 1040.0, "Chance Shard"),
    (869.0, 1040.0, "Artificer's Shard"),
];
/// Weit auseinander liegende Plätze für die grobe Suche.
const PROBES: [usize; 12] = [0, 2, 5, 9, 14, 17, 21, 25, 27, 32, 33, 36];

/// So deutlich hebt sich der Rahmen eines Platzes von seiner Umgebung ab.
const FRAME: f64 = 0.3;
/// So viele Plätze müssen zu sehen sein, sonst ist es nicht diese Truhe. Den Rest darf ein Fenster verdecken.
const SEEN: usize = 26;

/// Sind mehr Plätze unklar, gilt keiner mehr als leer.
const COVERED: usize = 3;

/// Ziffern der Stapelgröße: so hoch ist ein Muster, so weit steht es links über.
const TALL: usize = 28;
const EDGE: usize = 2;
/// Niedriger als 0,6 geht nicht: das Bild der Annullierungssphäre ähnelt dann einer verdeckten Ziffer.
/// Ab hier ist es eine Ziffer, darunter keine. Dazwischen ist es unklar.
const DIGIT: f64 = 0.66;
const NO_DIGIT: f64 = 0.6;
/// So viel besser als die zweitbeste Ziffer muss sie passen.
const AHEAD: f64 = 0.05;
/// Der Ausschnitt links oben im Platz, in dem die Zahl steht.
const CUT: (usize, usize) = (86, 40);
/// Zahlen sind weiß. Ohne so helle Stellen steht im Platz keine.
const DIM: f64 = 130.0;
/// Jede einzelne Seite des Rahmens muss zu sehen sein, sonst verdeckt etwas den halben Platz.
const SIDE: f64 = 0.12;

/// Ein Bildschirmfoto, je Bildpunkt Rot, Grün, Blau.
#[derive(Clone)]
pub struct Shot {
    width: usize,
    height: usize,
    rgb: Vec<u8>,
}

impl Shot {
    /// `None`, wenn die Daten nicht zur Größe passen.
    pub fn new(width: usize, height: usize, rgb: Vec<u8>) -> Option<Self> {
        let fits = width > 0 && height > 0 && width <= 16_384 && height <= 16_384;
        (fits && rgb.len() == width * height * 3).then(|| Self { width, height, rgb }.stretched())
    }

    /// Bei HDR kommt das Bild oft flau an: Schwarz und Weiß wieder an ihren Platz.
    fn stretched(mut self) -> Self {
        let mut count = [0usize; 256];
        for v in &self.rgb {
            count[usize::from(*v)] += 1;
        }
        let share = |part: f64| {
            let wanted = (self.rgb.len() as f64 * part) as usize;
            let mut sum = 0;
            count.iter().position(|n| {
                sum += n;
                sum > wanted
            })
        };
        let (black, white) = (share(0.01).unwrap_or(0), share(0.9995).unwrap_or(255));
        // Ein normales Bild bleibt, wie es ist.
        if white >= black + 40 && (black > 12 || white < 200) {
            let (black, range) = (black as f64, (white - black) as f64);
            let table: Vec<u8> = (0..256)
                .map(|v| ((f64::from(v) - black) * 255.0 / range).clamp(0.0, 255.0) as u8)
                .collect();
            for v in &mut self.rgb {
                *v = table[usize::from(*v)];
            }
        }
        self
    }

    /// Ganz schwarz: das Spiel lässt sich in diesem Modus nicht fotografieren.
    pub fn blank(&self) -> bool {
        self.rgb.iter().all(|v| *v < 8)
    }

    /// Schrift ist weiß, die Bilder dahinter sind bunt: der schwächste Farbanteil trennt beides.
    fn pale(&self, x: isize, y: isize) -> f64 {
        let clamp = |v: isize, most: usize| usize::try_from(v).unwrap_or(0).min(most - 1);
        let at = (clamp(y, self.height) * self.width + clamp(x, self.width)) * 3;
        f64::from(self.rgb[at..at + 3].iter().copied().min().unwrap_or(0))
    }
}

/// Was die Truhe zeigt.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tab {
    /// In dieser Größe war sie zu sehen, 1 ist die übliche. Hilft beim nächsten Mal suchen.
    pub size: f64,
    /// Englischer Name und Menge. 0: der Platz ist leer.
    pub counts: Vec<(&'static str, u32)>,
    /// Verdeckt oder nicht sicher lesbar.
    pub unclear: Vec<&'static str>,
}

/// Lage der Truhe im Bild.
#[derive(Debug, Clone, Copy)]
struct Place {
    x: f64,
    y: f64,
    scale: f64,
}

/// `None`, wenn die Währungstruhe nicht offen ist oder `stop` die Suche beendet.
/// `size`: nur in dieser Größe suchen. Alle durchzugehen dauert ohne Truhe Sekunden.
pub fn read(shot: &Shot, size: Option<f64>, stop: &dyn Fn() -> bool) -> Option<Tab> {
    let sums = Sums::new(shot);
    let (place, size) = find(&sums, size, stop)?;
    let digits = digits(place.scale);
    let mut tab = Tab { size, ..Tab::default() };
    for (x, y, name) in SLOTS {
        let (x, y) = (place.x + x * place.scale, place.y + y * place.scale);
        let seen = sums.frame(x, y, place.scale) >= FRAME && sums.whole(x, y, place.scale);
        match seen.then(|| amount(shot, &digits, x, y, place.scale)).flatten() {
            Some(n) => tab.counts.push((name, n)),
            None => tab.unclear.push(name),
        }
    }
    if tab.unclear.len() > COVERED {
        // Ein Fenster liegt über der Truhe: ein halb verdeckter Platz sieht leer aus und ist es nicht.
        let (sure, empty): (Vec<_>, Vec<_>) = tab.counts.into_iter().partition(|(_, n)| *n > 0);
        tab.counts = sure;
        tab.unclear.extend(empty.into_iter().map(|(name, _)| name));
    }
    Some(tab)
}

/// Summen über Rechtecke in vier Zugriffen, auch zwischen den Bildpunkten.
struct Sums {
    width: usize,
    height: usize,
    sum: Vec<u32>,
}

impl Sums {
    fn new(shot: &Shot) -> Self {
        let wide = shot.width + 1;
        let mut sum = vec![0u32; wide * (shot.height + 1)];
        for (y, line) in shot.rgb.chunks_exact(shot.width * 3).enumerate() {
            let mut row = 0u32;
            for (x, p) in line.as_chunks::<3>().0.iter().enumerate() {
                row += (u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])) / 3;
                // Differenzen stimmen auch nach einem Überlauf.
                sum[(y + 1) * wide + x + 1] = sum[y * wide + x + 1].wrapping_add(row);
            }
        }
        Self {
            width: shot.width,
            height: shot.height,
            sum,
        }
    }

    /// Mittlere Helligkeit, auf ganze Bildpunkte gerundet. Außerhalb des Bildes: `None`.
    fn mean(&self, left: f64, top: f64, right: f64, bottom: f64) -> Option<f64> {
        let (l, t) = (left.round(), top.round());
        let (r, b) = (right.round().max(l + 1.0), bottom.round().max(t + 1.0));
        if l < 0.0 || t < 0.0 || r > self.width as f64 || b > self.height as f64 {
            return None;
        }
        let (l, t, r, b) = (l as usize, t as usize, r as usize, b as usize);
        let at = |x: usize, y: usize| self.sum[y * (self.width + 1) + x];
        let sum = at(r, b)
            .wrapping_sub(at(l, b))
            .wrapping_sub(at(r, t))
            .wrapping_add(at(l, t));
        Some(f64::from(sum) / ((r - l) * (b - t)) as f64)
    }

    /// Helligkeit entlang eines Quadrats, dessen Seiten `from` bis `to` von der Mitte entfernt sind.
    fn sides(&self, x: f64, y: f64, from: f64, to: f64, half: f64) -> Option<[f64; 4]> {
        Some([
            self.mean(x - to, y - half, x - from, y + half)?,
            self.mean(x + from, y - half, x + to, y + half)?,
            self.mean(x - half, y - to, x + half, y - from)?,
            self.mean(x - half, y + from, x + half, y + to)?,
        ])
    }

    fn ring(&self, x: f64, y: f64, from: f64, to: f64, half: f64) -> Option<f64> {
        Some(self.sides(x, y, from, to, half)?.iter().sum::<f64>() / 4.0)
    }

    /// Nichts liegt über dem Rahmen.
    fn whole(&self, x: f64, y: f64, scale: f64) -> bool {
        // Je Seite zwei Hälften, damit auch eine verdeckte Ecke auffällt.
        let clear = |along: f64| {
            let part = |from: f64, to: f64| {
                let (from, to, half, mid) = (from * scale, to * scale, 19.0 * scale, along * scale);
                Some([
                    self.mean(x - to, y + mid - half, x - from, y + mid + half)?,
                    self.mean(x + from, y + mid - half, x + to, y + mid + half)?,
                    self.mean(x + mid - half, y - to, x + mid + half, y - from)?,
                    self.mean(x + mid - half, y + from, x + mid + half, y + to)?,
                ])
            };
            let pair = part(55.5, 58.5).zip(part(50.0, 54.5));
            pair.is_some_and(|(line, inside)| {
                let mut both = line.iter().zip(inside);
                both.all(|(l, d)| (l - d) / (l + d + 6.0) >= SIDE)
            })
        };
        clear(-20.0) && clear(20.0)
    }

    /// Wie sehr hier der Rahmen eines Platzes liegt: heller Strich, innen und außen dunkel. Höchstens 1.
    fn frame(&self, x: f64, y: f64, scale: f64) -> f64 {
        let ring = |from: f64, to: f64| self.ring(x, y, from * scale, to * scale, 40.0 * scale);
        let Some(((line, inside), outside)) = ring(55.5, 58.5).zip(ring(50.0, 54.5)).zip(ring(60.5, 63.0)) else {
            return 0.0;
        };
        let dark = inside.max(outside);
        (line - dark) / (line + dark + 6.0)
    }

    /// Dasselbe für die grobe Suche: breiter, dafür trifft es auch daneben noch.
    fn rough(&self, x: f64, y: f64, scale: f64) -> f64 {
        let ring = |from: f64, to: f64| self.ring(x, y, from * scale, to * scale, 40.0 * scale);
        let Some((line, inside)) = ring(55.0, 59.5).zip(ring(48.0, 54.0)) else {
            return 0.0;
        };
        (line - inside) / (line + inside + 6.0)
    }
}

/// Sucht die Truhe, zuerst in der üblichen Größe.
fn find(sums: &Sums, size: Option<f64>, stop: &dyn Fn() -> bool) -> Option<(Place, f64)> {
    const SIZES: [f64; 11] = [1.0, 0.97, 1.03, 0.94, 1.06, 0.91, 1.09, 0.88, 1.12, 0.85, 1.15];
    let usual = sums.height as f64 / HEIGHT;
    let sizes = size.map_or(SIZES.to_vec(), |s| vec![s]);
    sizes
        .into_iter()
        .take_while(|_| !stop())
        .find_map(|size| Some((find_at(sums, usual * size)?, size)))
}

fn find_at(sums: &Sums, scale: f64) -> Option<Place> {
    const STEP: f64 = 2.5;
    let step = STEP * scale;
    if step < 0.7 {
        return None;
    }
    // Die Truhe liegt am linken Rand, auch auf breiten Bildschirmen.
    let columns = ((1950.0 * scale).min(sums.width as f64) / step) as usize;
    let rows = (sums.height as f64 / step) as usize;
    if columns == 0 || rows == 0 {
        return None;
    }
    let mut map = vec![0f32; columns * rows];
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get().clamp(1, 4));
    std::thread::scope(|s| {
        for (part, chunk) in map.chunks_mut(columns * rows.div_ceil(threads)).enumerate() {
            let first = part * rows.div_ceil(threads);
            s.spawn(move || {
                for (i, v) in chunk.iter_mut().enumerate() {
                    let (x, y) = ((i % columns) as f64 * step, (first + i / columns) as f64 * step);
                    *v = sums.rough(x, y, scale) as f32;
                }
            });
        }
    });
    let mut best = (0f32, Place { x: 0.0, y: 0.0, scale });
    for fine in [1.0, 0.99, 1.01] {
        let probes = PROBES.map(|i| {
            let (x, y, _) = SLOTS[i];
            ((x * fine / STEP).round() as isize, (y * fine / STEP).round() as isize)
        });
        // Bis zu 70 Einheiten darf die Ecke außerhalb liegen: manche Fotos sind knapp.
        let reach = (72.0 / STEP) as isize;
        for oy in -4 * reach..rows as isize {
            for ox in -reach..columns as isize {
                let total: f32 = probes
                    .iter()
                    .map(|(x, y)| {
                        let (x, y) = (ox + x, oy + y);
                        let inside = (0..columns as isize).contains(&x) && (0..rows as isize).contains(&y);
                        if inside {
                            map[y as usize * columns + x as usize]
                        } else {
                            0.0
                        }
                    })
                    .sum();
                if total > best.0 {
                    let place = Place {
                        x: ox as f64 * step,
                        y: oy as f64 * step,
                        scale: scale * fine,
                    };
                    best = (total, place);
                }
            }
        }
    }
    let place = settle(sums, best.1);
    let seen = SLOTS
        .iter()
        .filter(|(x, y, _)| sums.frame(place.x + x * place.scale, place.y + y * place.scale, place.scale) >= FRAME);
    (seen.count() >= SEEN).then_some(place)
}

/// Rückt die grobe Lage zurecht, bis kein Schritt mehr hilft.
fn settle(sums: &Sums, mut place: Place) -> Place {
    let score = |p: Place| -> f64 {
        let at = |(x, y, _): &(f64, f64, &str)| sums.frame(p.x + x * p.scale, p.y + y * p.scale, p.scale);
        SLOTS.iter().map(at).sum()
    };
    let mut best = score(place);
    for step in [2.0, 1.0, 0.5, 0.25] {
        for _ in 0..20 {
            let before = best;
            let px = step * place.scale.max(0.4);
            // Größer oder kleiner um die Mitte der Truhe, sonst wandern alle Plätze mit.
            let zoom = |by: f64| Place {
                x: place.x - 667.0 * place.scale * by,
                y: place.y - 640.0 * place.scale * by,
                scale: place.scale * (1.0 + by),
            };
            let shift = |x: f64, y: f64| Place {
                x: place.x + x,
                y: place.y + y,
                ..place
            };
            let tries = [
                shift(px, 0.0),
                shift(-px, 0.0),
                shift(0.0, px),
                shift(0.0, -px),
                zoom(0.0016 * step),
                zoom(-0.0016 * step),
            ];
            for p in tries {
                let s = score(p);
                if s > best {
                    (best, place) = (s, p);
                }
            }
            if best <= before {
                break;
            }
        }
    }
    place
}

struct Digit {
    value: u32,
    wide: usize,
    /// Helligkeit je Bildpunkt, Mittel 0 und Streuung 1. `None` zählt nicht.
    points: Vec<Option<f64>>,
}

static DIGITS: LazyLock<Vec<Digit>> = LazyLock::new(|| {
    let mut lines = include_str!("../data/digits.txt")
        .lines()
        .filter(|l| !l.starts_with('#'));
    let mut all = Vec::new();
    while let Some(value) = lines.next().and_then(|l| l.trim().parse().ok()) {
        let rows: Vec<&str> = lines.by_ref().take(TALL).collect();
        let points = rows
            .iter()
            .flat_map(|r| r.chars())
            .map(|c| c.to_digit(16).map(|v| f64::from(v) * 17.0));
        all.push(Digit {
            value,
            wide: rows.first().map_or(0, |r| r.len()),
            points: points.collect(),
        });
    }
    all
});

/// Die Muster so unscharf, wie das Spiel sie in dieser Größe zeichnet.
fn digits(scale: f64) -> Vec<Digit> {
    DIGITS
        .iter()
        .map(|d| {
            let at = |x: isize, y: isize| -> f64 {
                let inside = x >= 0 && y >= 0 && x < d.wide as isize && y < TALL as isize;
                let point = inside.then(|| d.points[y as usize * d.wide + x as usize]);
                point.flatten().unwrap_or(0.0)
            };
            let blurred = |i: usize| soften(at, (i % d.wide) as f64, (i / d.wide) as f64, scale);
            let raw: Vec<Option<f64>> = (0..d.points.len()).map(|i| d.points[i].map(|_| blurred(i))).collect();
            let n = raw.iter().flatten().count() as f64;
            let mean = raw.iter().flatten().sum::<f64>() / n;
            let spread = (raw.iter().flatten().map(|v| (v - mean).powi(2)).sum::<f64>() / n).sqrt();
            let points = raw.iter().map(|v| v.map(|v| (v - mean) / spread.max(1.0))).collect();
            Digit { points, ..*d }
        })
        .collect()
}

/// Mittel über die Fläche, die ein Bildpunkt in dieser Größe bedeckt.
fn soften(at: impl Fn(isize, isize) -> f64, x: f64, y: f64, scale: f64) -> f64 {
    let reach = (0.5 / scale).max(0.5);
    let (mut sum, mut weight) = (0.0, 0.0);
    let most = reach.ceil() as isize;
    for dy in -most..=most {
        for dx in -most..=most {
            let part = |d: isize| (reach + 0.5 - (d as f64).abs()).clamp(0.0, 1.0);
            let w = part(dx) * part(dy);
            sum += w * at(x as isize + dx, y as isize + dy);
            weight += w;
        }
    }
    sum / weight
}

/// Die Menge auf einem Platz, 0 wenn er leer ist. `None`: nicht sicher.
fn amount(shot: &Shot, digits: &[Digit], x: f64, y: f64, scale: f64) -> Option<u32> {
    let (wide, tall) = CUT;
    let cut: Vec<f64> = (0..wide * tall)
        .map(|i| {
            let (cx, cy) = ((i % wide) as f64 - 48.0, (i / wide) as f64 - 50.0);
            sample(shot, x + cx * scale, y + cy * scale, scale)
        })
        .collect();
    let (mut value, mut found) = (0, 0);
    let (mut xs, mut ys) = (2..=8, 0..=8);
    loop {
        let mut fits: Vec<(f64, &Digit, usize, usize)> = digits
            .iter()
            .filter_map(|d| best(&cut, d, xs.clone(), ys.clone()))
            .collect();
        fits.sort_by(|a, b| b.0.total_cmp(&a.0));
        let Some(&(score, digit, at, row)) = fits.first() else {
            break;
        };
        if score < NO_DIGIT {
            break;
        }
        let second = fits.get(1).map_or(0.0, |f| f.0);
        if score < DIGIT || score - second < AHEAD || found == 5 {
            return None;
        }
        value = value * 10 + digit.value;
        found += 1;
        let end = at + digit.wide - 2 * EDGE;
        xs = end..=end + 6;
        ys = row.saturating_sub(1)..=row + 1;
    }
    if found > 0 {
        return (value > 0).then_some(value);
    }
    let bright = cut.iter().filter(|v| **v > DIM).count();
    (bright < 4).then_some(0)
}

/// Der Farbanteil an einer Stelle, bei großen Bildern über die Fläche gemittelt.
fn sample(shot: &Shot, x: f64, y: f64, scale: f64) -> f64 {
    let (x, y) = (x - 0.5 + scale * 0.5, y - 0.5 + scale * 0.5);
    let (left, top) = (x.floor(), y.floor());
    let (fx, fy) = (x - left, y - top);
    let at = |dx: isize, dy: isize| shot.pale(left as isize + dx, top as isize + dy);
    let upper = at(0, 0) * (1.0 - fx) + at(1, 0) * fx;
    let lower = at(0, 1) * (1.0 - fx) + at(1, 1) * fx;
    upper * (1.0 - fy) + lower * fy
}

/// Wie gut die Ziffer passt, höchstens 1, und wo. Verglichen werden nur Ziffer und ihr schwarzer Rand:
/// dahinter liegt das Bild der Währung.
fn best<'d>(
    cut: &[f64],
    digit: &'d Digit,
    xs: std::ops::RangeInclusive<usize>,
    ys: std::ops::RangeInclusive<usize>,
) -> Option<(f64, &'d Digit, usize, usize)> {
    let mut top: Option<(f64, &Digit, usize, usize)> = None;
    for y in ys.filter(|y| y + TALL <= CUT.1) {
        for x in xs.clone().filter(|x| x + digit.wide <= CUT.0) {
            let (mut n, mut sum, mut squares, mut both) = (0.0, 0.0, 0.0, 0.0);
            for (i, p) in digit.points.iter().enumerate() {
                let Some(p) = p else { continue };
                let v = cut[(y + i / digit.wide) * CUT.0 + x + i % digit.wide];
                n += 1.0;
                sum += v;
                squares += v * v;
                both += v * p;
            }
            let spread = squares / n - (sum / n).powi(2);
            let score = both / n / (spread + 60.0).sqrt();
            if top.is_none_or(|t| score > t.0) {
                top = Some((score, digit, x, y));
            }
        }
    }
    top
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(shot: &Shot) -> Option<Tab> {
        read(shot, None, &|| false)
    }

    /// Eine gezeichnete Truhe: Rahmen, blauer Grund, Zahl. Ohne Bilder aus dem Spiel.
    fn drawn(height: usize, amounts: &[(&str, u32)]) -> Shot {
        let scale = height as f64 / HEIGHT;
        let width = height * 16 / 9;
        let mut rgb = vec![0u8; width * height * 3];
        for (i, v) in rgb.iter_mut().enumerate() {
            *v = 10 + (i / 3 * 7 % 23) as u8;
        }
        let mut canvas = Vec::new();
        for (x, y, name) in SLOTS {
            let amount = amounts.iter().find(|(n, _)| *n == name).map_or(0, |(_, n)| *n);
            canvas.push((x + 20.0, y + 160.0, amount));
        }
        for py in 0..height {
            for px in 0..width {
                // Der Mittelpunkt des Bildpunkts, in den Maßen der Truhe.
                let (ux, uy) = ((px as f64 + 0.5) / scale - 0.5, (py as f64 + 0.5) / scale - 0.5);
                let Some((sx, sy, n)) = canvas
                    .iter()
                    .find(|(x, y, _)| (ux - x).abs().max((uy - y).abs()) < 63.5)
                else {
                    continue;
                };
                let (dx, dy) = (ux - sx, uy - sy);
                let color = match dx.abs().max(dy.abs()) {
                    d if d > 58.5 => [8, 8, 8],
                    d if d > 55.5 => [90, 75, 50],
                    d if d > 50.0 => [14, 12, 10],
                    _ if *n == 0 => [16, 16, 16],
                    _ => [10, 10, 45],
                };
                let at = (py * width + px) * 3;
                rgb[at..at + 3].copy_from_slice(&color);
                if *n > 0
                    && let Some(v) = ink(*n, dx + 48.0, dy + 50.0, scale)
                {
                    rgb[at..at + 3].copy_from_slice(&[v, v, v]);
                }
            }
        }
        Shot::new(width, height, rgb).unwrap()
    }

    fn ink(amount: u32, x: f64, y: f64, scale: f64) -> Option<u8> {
        let mut left = 4.0;
        for c in amount.to_string().chars() {
            let digit = DIGITS.iter().find(|d| Some(d.value) == c.to_digit(10)).unwrap();
            let point = |x: isize, y: isize| {
                let inside = x >= 0 && y >= 0 && x < digit.wide as isize && y < TALL as isize;
                inside
                    .then(|| digit.points[y as usize * digit.wide + x as usize])
                    .flatten()
            };
            let (dx, dy) = (x - left, y - 4.0);
            if point(dx.round() as isize, dy.round() as isize).is_some() {
                return Some(soften(|x, y| point(x, y).unwrap_or(0.0), dx.round(), dy.round(), scale) as u8);
            }
            left += (digit.wide - 2 * EDGE) as f64 + 3.0;
        }
        None
    }

    const HAVE: [(&str, u32); 8] = [
        ("Orb of Transmutation", 162),
        ("Exalted Orb", 287),
        ("Chaos Orb", 3405),
        ("Divine Orb", 9),
        ("Vaal Orb", 71),
        ("Greater Jeweller's Orb", 5),
        ("Scroll of Wisdom", 98),
        ("Artificer's Shard", 6),
    ];

    #[test]
    fn amounts_are_read_at_common_sizes() {
        for height in [1080, 1440, 2160] {
            let tab = look(&drawn(height, &HAVE)).unwrap();
            assert_eq!(tab.unclear, [""; 0], "{height}");
            for (_, _, name) in SLOTS {
                let real = HAVE.iter().find(|(n, _)| *n == name).map_or(0, |(_, n)| *n);
                assert!(
                    tab.counts.contains(&(name, real)),
                    "{height}: {name} {real}, {:?}",
                    tab.counts
                );
            }
        }
    }

    #[test]
    fn a_covered_slot_is_never_empty() {
        let mut shot = drawn(1080, &HAVE);
        // Ein Tooltip über den ersten beiden Spalten, von oben bis unter die erhabenen Sphären.
        for y in 120..430 {
            let at = (y * shot.width + 40) * 3;
            shot.rgb[at..at + 130 * 3].fill(4);
        }
        let tab = look(&shot).unwrap();
        assert!(tab.unclear.contains(&"Exalted Orb") && tab.unclear.contains(&"Mirror of Kalandra"));
        assert!(tab.counts.iter().all(|(_, n)| *n > 0));
        assert!(tab.counts.contains(&("Divine Orb", 9)));
    }

    #[test]
    fn the_search_can_be_narrowed_and_stopped() {
        let shot = drawn(1080, &HAVE);
        assert_eq!(read(&shot, Some(1.0), &|| false), look(&shot));
        assert_eq!(read(&shot, Some(0.85), &|| false), None);
        assert_eq!(read(&shot, None, &|| true), None);
    }

    #[test]
    fn anything_else_is_not_the_tab() {
        let noise = |i: usize| (i.wrapping_mul(2_654_435_761) >> 13) as u8;
        let shot = Shot::new(960, 540, (0..960 * 540 * 3).map(noise).collect()).unwrap();
        assert_eq!(look(&shot), None);
        assert!(!shot.blank());
        let black = Shot::new(960, 540, vec![0; 960 * 540 * 3]).unwrap();
        assert!(black.blank());
        assert_eq!(look(&black), None);
        assert!(Shot::new(10, 10, vec![0; 3]).is_none());
        assert_eq!(look(&Shot::new(1, 1, vec![9; 3]).unwrap()), None);
    }

    #[test]
    fn every_slot_is_a_known_good() {
        for (_, _, name) in SLOTS {
            assert_eq!(crate::rates::good_name(name), Some(name));
        }
    }
}

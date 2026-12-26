//! Liest kleine ZIP-Dateien, wie sie Guide-Seiten zum Herunterladen anbieten. Nur im Speicher:
//! Namen aus dem Archiv werden nie zu Pfaden.

use std::io::Read as _;

const ENTRY: &[u8] = b"PK\x01\x02";
const END: &[u8] = b"PK\x05\x06";
const TOGETHER: usize = 4;

fn number(b: &[u8], at: usize, len: usize) -> Option<usize> {
    let bytes = b.get(at..at.checked_add(len)?)?;
    Some(bytes.iter().rev().fold(0, |n, b| n << 8 | usize::from(*b)))
}

/// Der Inhalt aller Dateien mit dieser Endung, höchstens `most` Stück zu je `most_bytes`
/// und zusammen höchstens [`TOGETHER`]-mal so viel. Kaputtes und Größeres fehlt einfach.
pub fn files(zip: &[u8], ending: &str, most: usize, most_bytes: usize) -> Vec<Vec<u8>> {
    // Das Verzeichnis steht am Ende, dahinter höchstens ein Kommentar.
    let end = zip.windows(END.len()).rposition(|w| w == END);
    let mut at = end.and_then(|e| number(zip, e + 16, 4)).unwrap_or(zip.len());
    let mut out = Vec::new();
    let (mut tried, mut left) = (0, most_bytes.saturating_mul(TOGETHER));
    while tried < most && left > 0 && zip.get(at..).is_some_and(|z| z.starts_with(ENTRY)) {
        let Some((name, next)) = name(zip, at) else { break };
        if name.to_ascii_lowercase().ends_with(ending.as_bytes()) {
            tried += 1;
            let limit = most_bytes.min(left);
            let found = content(zip, at, limit);
            // Auch Verworfenes wurde ausgepackt.
            left -= found.as_ref().map_or(limit, Vec::len);
            out.extend(found);
        }
        at = next;
    }
    out
}

/// Name des Eintrags und wo der nächste beginnt.
fn name(zip: &[u8], at: usize) -> Option<(&[u8], usize)> {
    let start = at + 46;
    let end = start + number(zip, at + 28, 2)?;
    let next = end + number(zip, at + 30, 2)? + number(zip, at + 32, 2)?;
    Some((zip.get(start..end)?, next))
}

fn content(zip: &[u8], at: usize, most_bytes: usize) -> Option<Vec<u8>> {
    let method = number(zip, at + 10, 2)?;
    let packed = number(zip, at + 20, 4)?;
    let local = number(zip, at + 42, 4)?;
    let start = local + 30 + number(zip, local + 26, 2)? + number(zip, local + 28, 2)?;
    let data = zip.get(start..start.checked_add(packed)?)?;
    let mut out = Vec::new();
    // Eins mehr lesen als erlaubt: so fällt auf, was zu groß ist, ohne es ganz auszupacken.
    let limit = most_bytes as u64 + 1;
    match method {
        0 => data.take(limit).read_to_end(&mut out).ok()?,
        8 => flate2::read::DeflateDecoder::new(data)
            .take(limit)
            .read_to_end(&mut out)
            .ok()?,
        _ => return None,
    };
    (out.len() <= most_bytes).then_some(out)
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use super::*;

    fn pack(entries: &[(&str, &[u8], bool)]) -> Vec<u8> {
        let (mut out, mut list) = (Vec::new(), Vec::new());
        for (name, data, deflate) in entries {
            let packed = if *deflate {
                let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
                e.write_all(data).unwrap();
                e.finish().unwrap()
            } else {
                data.to_vec()
            };
            let le = |n: usize, len: usize| {
                (0..len)
                    .map(|i| n.to_le_bytes().get(i).copied().unwrap_or(0))
                    .collect::<Vec<u8>>()
            };
            let method = if *deflate { 8 } else { 0 };
            let head = [
                le(20, 2),
                le(0, 2),
                le(method, 2),
                le(0, 8),
                le(packed.len(), 4),
                le(data.len(), 4),
                le(name.len(), 2),
                le(0, 2),
            ]
            .concat();
            list.extend([ENTRY, &le(20, 2), &head, &le(0, 10), &le(out.len(), 4), name.as_bytes()].concat());
            out.extend([b"PK\x03\x04", &head[..], name.as_bytes(), &packed].concat());
        }
        let start = out.len();
        out.extend(&list);
        out.extend(
            [
                END,
                &[0; 8],
                &list.len().to_le_bytes()[..4],
                &start.to_le_bytes()[..4],
                &[0; 2],
            ]
            .concat(),
        );
        out
    }

    #[test]
    fn reads_the_wanted_files_and_nothing_too_big() {
        let bomb = vec![b'x'; 5000];
        let zip = pack(&[
            ("a.build", b"eins", true),
            ("../../b.BUILD", b"zwei", false),
            ("bild.png", b"nein", false),
            ("bombe.build", &bomb, true),
        ]);
        assert_eq!(files(&zip, ".build", 10, 1000), [b"eins".to_vec(), b"zwei".to_vec()]);
        assert_eq!(files(&zip, ".build", 1, 1000).len(), 1);
        // Abgeschnitten oder verfälscht darf es nichts finden, aber nie abstürzen.
        for i in 0..zip.len() {
            files(&zip[..i], ".build", 10, 1000);
            let mut broken = zip.clone();
            broken[i] = 0xff;
            files(&broken, ".build", 10, 1000);
        }
    }

    #[test]
    fn a_bomb_is_not_unpacked_again_and_again() {
        // Lauter zu große Einträge, danach ein guter: vorher wurde jeder einzelne ausgepackt.
        let big = vec![b' '; 5000];
        let mut entries: Vec<(&str, &[u8], bool)> = vec![("a.build", &big, true); 50];
        entries.push(("gut.build", b"x", true));
        assert!(files(&pack(&entries), ".build", 40, 1000).is_empty());
        assert_eq!(files(&pack(&entries[48..]), ".build", 40, 1000), [b"x"]);
    }
}

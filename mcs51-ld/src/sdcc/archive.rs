//! Archives of `ar`, the format of `.a`, `.rlib` and the `.lib` files of SDCC.

pub const START: &[u8] = b"!<arch>\n";
const HEADER: usize = 60;
/// Names that are longer than a header has room for are in this member.
const LONG_NAMES: &str = "//";
/// Tables that name the members with a symbol. `ld.lld` looks into the members instead.
const SYMBOL_TABLES: [&str; 3] = ["/", "/SYM64/", "__.SYMDEF"];

pub struct Member<T> {
    pub name: String,
    pub contents: T,
}

/// The members without the tables. `None` if the archive is damaged.
pub fn read(file: &[u8]) -> Option<Vec<Member<&[u8]>>> {
    let mut rest = file.strip_prefix(START)?;
    let (mut members, mut long) = (Vec::new(), &b""[..]);
    while !rest.is_empty() {
        let (header, contents) = rest.split_at_checked(HEADER)?;
        let field = |range: std::ops::Range<usize>| Some(str::from_utf8(&header[range]).ok()?.trim_end());
        let contents = contents.get(..field(48..58)?.parse().ok()?)?;
        // The next header is at an even offset. The last member may lack the byte for it.
        rest = rest.get(HEADER + contents.len().next_multiple_of(2)..).unwrap_or_default();
        let name = match field(0..16)? {
            LONG_NAMES => {
                long = contents;
                continue;
            }
            name if SYMBOL_TABLES.contains(&name) => continue,
            name => match name.strip_prefix('/') {
                Some(at) => long.get(at.parse().ok()?..)?.split(|byte| *byte == b'\n').next()?,
                None => name.as_bytes(),
            },
        };
        let name = String::from_utf8_lossy(name.strip_suffix(b"/").unwrap_or(name)).into_owned();
        members.push(Member { name, contents });
    }
    Some(members)
}

/// An archive without a table of symbols.
pub fn write<T: AsRef<[u8]>>(members: &[Member<T>]) -> Vec<u8> {
    let mut long = String::new();
    let mut body = Vec::new();
    for Member { name, contents } in members {
        push(&mut body, &format!("/{}", long.len()), contents.as_ref());
        long += name;
        long += "/\n";
    }
    let mut file = START.to_vec();
    push(&mut file, LONG_NAMES, long.as_bytes());
    file.extend(body);
    file
}

fn push(file: &mut Vec<u8>, name: &str, contents: &[u8]) {
    let size = contents.len();
    file.extend(format!("{name:16}{:12}{:6}{:6}{:8}{size:<10}`\n", 0, 0, 0, 644).bytes());
    file.extend(contents);
    file.resize(file.len().next_multiple_of(2), b'\n');
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(file: &[u8]) -> Vec<(String, &[u8])> {
        read(file).unwrap().into_iter().map(|m| (m.name, m.contents)).collect()
    }

    #[test]
    fn what_is_written_can_be_read() {
        let member = |name: &str, contents: &'static [u8]| Member { name: name.into(), contents };
        let file =
            write(&[member("a.rel", b"odd"), member("a name longer than 16 bytes.o", b""), member("b", b"even")]);
        let expected = [("a.rel", &b"odd"[..]), ("a name longer than 16 bytes.o", b""), ("b", b"even")];
        assert_eq!(names(&file), expected.map(|(name, contents)| (name.to_string(), contents)));
    }

    #[test]
    fn short_names_end_with_a_slash_and_tables_are_no_members() {
        let mut file = START.to_vec();
        push(&mut file, "/", b"\0\0\0\0");
        push(&mut file, "a.rel/", b"x");
        file.pop();
        assert_eq!(names(&file), [("a.rel".to_string(), &b"x"[..])]);
    }

    #[test]
    fn damaged_archives_are_no_archives() {
        let whole = write(&[Member { name: "a".into(), contents: b"contents" }]);
        for damaged in [&whole[..whole.len() - 1], &whole[..20], b"", b"!<thin>\n", b"XH3\n"] {
            assert!(read(damaged).is_none());
        }
    }
}

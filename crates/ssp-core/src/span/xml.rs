use super::refusal::Refusal;
use super::tag::Tag;
use quick_xml::Reader;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesRef, Event};
use std::io::BufRead;

pub(super) trait Elements {
    fn opened(&mut self, path: &[Tag]);
    fn closed(&mut self, path: &[Tag], text: &str) -> Result<(), Refusal>;
}

fn refused(error: quick_xml::Error) -> Refusal {
    match error {
        quick_xml::Error::Io(error) => Refusal::Read(error.to_string()),
        error => Refusal::Malformed(error.to_string()),
    }
}

fn push_entity(text: &mut String, reference: &BytesRef<'_>) -> Result<(), Refusal> {
    if let Some(character) = reference.resolve_char_ref().map_err(refused)? {
        text.push(character);
        return Ok(());
    }
    let known = resolve_predefined_entity(reference)
        .ok_or_else(|| Refusal::Malformed(format!("the entity {} is not known", &**reference)))?;
    text.push_str(known);
    Ok(())
}

pub(super) fn stream(source: impl BufRead, elements: &mut impl Elements) -> Result<(), Refusal> {
    let mut reader = Reader::from_reader(source);
    let mut buffer = Vec::new();
    let mut path: Vec<Tag> = Vec::new();
    let mut text = String::new();
    loop {
        match reader.read_event_into(&mut buffer).map_err(refused)? {
            Event::Start(start) => {
                path.push(Tag::of(start.local_name().into_inner()));
                text.clear();
                elements.opened(&path);
            }
            Event::Empty(start) => {
                path.push(Tag::of(start.local_name().into_inner()));
                elements.opened(&path);
                elements.closed(&path, "")?;
                path.pop();
            }
            Event::Text(part) => text.push_str(&part),
            Event::GeneralRef(reference) => push_entity(&mut text, &reference)?,
            Event::End(_) => {
                elements.closed(&path, text.trim())?;
                path.pop();
                text.clear();
            }
            Event::Eof if path.is_empty() => return Ok(()),
            Event::Eof => return Err(Refusal::Truncated),
            _ => {}
        }
        buffer.clear();
    }
}

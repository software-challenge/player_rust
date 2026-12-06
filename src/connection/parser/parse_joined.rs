use quick_xml::Reader;

use crate::error::{ClientError, ErrorKind};

/// Parses the answer to the join request and returns the room id.
pub fn parse_joined(xml: &[u8]) -> Result<Box<str>, ClientError> {
    let error = |message: &str| {
        ClientError::new(ErrorKind::Join, message).with_context(String::from_utf8_lossy(xml))
    };

    let xml_str = std::str::from_utf8(xml)
        .map_err(|source| error("the answer to the join request is not valid UTF-8").with_source(source))?;
    let mut reader = Reader::from_str(xml_str);

    loop {
        let event = reader.read_event()
            .map_err(|source| error("the answer to the join request is not valid XML").with_source(source))?;
        match event {
            quick_xml::events::Event::Empty(j) if j.name().as_ref() == "joined" =>  {
                for atrr in j.attributes() {
                    let attr = atrr
                        .map_err(|source| error("invalid attribute on <joined>").with_source(source))?;
                    if attr.key.as_ref() == "roomId" {
                        return Ok(Box::from(attr.value))
                    }
                }
            },
            quick_xml::events::Event::Eof => {break;}, 
            _ => {}
        }
    }
    Err(error("No <joined> element found in XML"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_joined_valid_xml() {
        let xml = b"<joined roomId=\"room123\"/>";
        let result = parse_joined(xml);
        assert!(result.is_ok());
        assert_eq!(result.unwrap().as_ref(), "room123");
    }

    #[test]
    fn test_parse_joined_without_joined_element() {
        let xml = b"<protocol><left roomId=\"room123\"/>";
        let error = parse_joined(xml).expect_err("missing <joined> should be rejected");

        assert_eq!(error.kind(), ErrorKind::Join);
        assert_eq!(error.context(), Some("<protocol><left roomId=\"room123\"/>"));
    }
}
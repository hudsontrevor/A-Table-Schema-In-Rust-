use crate::text_protocal::types::Errors;
use std::{fmt::Debug, str::FromStr};
/// A struct to hold a  requests payload before it being built or after prsing of a raw request.
#[allow(unused)]
#[derive(Clone, Debug)]
pub struct ParsedRequest {
    headers: RequestHeaders,
    sections: Option<Vec<Section>>,
    pay_len: usize,
}

#[allow(unused)]
impl ParsedRequest {
    /// initializes a new parsed request struct.
    pub fn new(request_type: impl Debug, sections: Option<Vec<Section>>) -> Self {
        Self {
            headers: RequestHeaders::new(request_type),
            sections,
            pay_len: 0,
        }
    }
    /// initializes a new Parsed request instance using the headers and sections provided.
    /// `Caution` : Using this function for requests that will eventually be sent over a network is discouraged. This object keeps a track and makes relevant changes on addition of sections updating the section pointers. This function does not go throught the sections in store to get their pointers.
    /// If the headers are credible then one can use this initializer for building a request to be sent over a network .
    pub fn new_with(headers: RequestHeaders, sections: Vec<Section>) -> Self {
        let mut pay_len: usize = 0;
        for sct in sections.iter() {
            pay_len += sct.1.len()
        }
        Self {
            headers,
            pay_len,
            sections: Some(sections),
        }
    }

    pub fn get_header(&self) -> &RequestHeaders {
        &self.headers
    }
    pub fn get_sections(&self) -> &Option<Vec<Section>> {
        &self.sections
    }
    pub fn add_section(&mut self, sect_head: &str, section: String) {
        if let None = self.sections {
            self.sections = Some(Vec::new())
        }
        self.headers
            .sction_pointers
            .push((sect_head.to_string(), self.pay_len));
        self.pay_len += section.len();
        self.sections
            .as_mut()
            .unwrap()
            .push(Section(sect_head.to_string(), section));
    }
}

#[allow(unused)]
#[derive(Clone, Debug)]
pub struct BuiltRequest {
    pub payload: String,
}

#[allow(unused)]
impl BuiltRequest {
    /// appends additional data to the BuiltRequest instance.
    pub fn append(&mut self, str: &str) -> &mut Self {
        self.payload += str;
        self
    }
}

/// A struct to hold request headers.
/// Comparisons of RequestHeaders are made in refrence to the request type only, that is two request headers match if the have the same request type.
#[derive(Debug, Clone)]
#[allow(unused)]
pub struct RequestHeaders {
    pub request_type: String,
    pub tags: Vec<String>,
    pub sction_pointers: Vec<(String, usize)>,
    pub payload_length: u64,
}

#[allow(unused)]
impl RequestHeaders {
    pub fn new(request_type: impl Debug) -> Self {
        Self {
            request_type: format!("{:?}", request_type).replace('"', ""),
            sction_pointers: Vec::new(),
            payload_length: 0,
            tags: Vec::new(),
        }
    }
}

#[allow(unused)]
impl PartialEq for RequestHeaders {
    fn eq(&self, other: &Self) -> bool {
        self.request_type == other.request_type
    }
}

#[allow(unused)]
#[derive(Clone)]
pub enum Request {
    ParsedRequest(ParsedRequest),
    BuiltRequest(BuiltRequest),
}

#[allow(unused)]
impl Request {
    pub fn is_built(&self) -> bool {
        match self {
            Request::BuiltRequest(_) => true,
            _ => false,
        }
    }
    /// Makes this enum into a built request, in a string format with externall data.
    pub fn into_built(&mut self, payload: String) {
        *self = Request::BuiltRequest(BuiltRequest { payload: payload });
    }

    pub fn is_being_parsed(&self) -> bool {
        match self {
            Request::ParsedRequest(_) => true,
            _ => false,
        }
    }
    pub fn get_if_built(&mut self) -> Result<&mut BuiltRequest, Errors> {
        match self {
            Request::BuiltRequest(built_txt) => Result::Ok(built_txt),
            _ => Err(Errors::NotBuilt),
        }
    }

    pub fn ref_if_parsing(&self) -> Result<&ParsedRequest, Errors> {
        match self {
            Request::ParsedRequest(req) => Ok(req),
            _ => Err(Errors::NotParsing),
        }
    }
    /// gets a refrence to the underlying data
    pub fn ref_if_built(&self) -> Result<&BuiltRequest, Errors> {
        match self {
            Self::BuiltRequest(str) => Ok(str),
            _ => Err(Errors::NotBuilt),
        }
    }
    /// gets a mutable refrence to the ParsedRequest variant, in parsing state, else an Errors variant `Errors::NotParsed`
    pub fn get_if_parsing(&mut self) -> Result<&mut ParsedRequest, Errors> {
        match self {
            Request::ParsedRequest(parsed_request) => Result::Ok(parsed_request),
            _ => Err(Errors::NotParsing),
        }
    }
    /// initializes a new request struct for request parsing , `Self::ParsedRequest`
    /// This struct assumes that the delivered struct is for request parsing and since the protocal dicatate that the headers be procced first before the sections the sections pool Vector is initialized as `Option::None`.
    pub fn construct(request_type: impl Debug) -> Self {
        Self::ParsedRequest(ParsedRequest::new(request_type, None))
    }
    /// takes in a string payload using it to initialize the `Self::BuiltRequest` variant of this enum.
    /// This variant stores the actual payload of data,in a string buffer , either from a request or to be sent over the network.
    pub fn to_structure(payload: String) -> Self {
        Request::BuiltRequest(BuiltRequest { payload })
    }

    fn seperated_by(str: &str, seperator: char) -> Vec<(&str, &str)> {
        let mut word = "";
        let mut requires: bool = false;
        let mut pairs: Vec<(&str, &str)> = Vec::new();
        for word_in in str.split(' ') {
            if *word_in != seperator.to_string() {
                if requires {
                    pairs.push((word, word_in));
                    requires = false;
                }
                word = word_in;
            } else {
                requires = true;
            }
        }
        pairs
    }

    pub fn read_headers_stem(
        str: &str,
        header_size: Option<HeaderAttributes>,
    ) -> Result<RequestHeaders, Errors> {
        let mut header = RequestHeaders::new(String::new());
        match str.split_once("\n") {
            None => return Err(Errors::IncompleteHeaders),
            Some((header_line, _)) => {
                if let Some(ref size) = header_size {
                    if !size.fits(&header_line.to_string()) {
                        return Err(Errors::InvalidHeaderLength);
                    }
                }
                let key_values = Self::seperated_by(header_line, ':');
                if key_values.len() != 4 {
                    return Err(Errors::IncompleteHeaders);
                }
                let mut count = 0;
                for (key, val) in key_values {
                    if key == "req" {
                        header.request_type = val.to_string();
                        count += 1;
                    }
                    if key == "tags" {
                        header.tags = val
                            .split(',')
                            .map(|str| str.to_string())
                            .collect::<Vec<String>>();
                        count += 1;
                    }
                    // also a hidden rule. if a user is to put the pay_length field before sec_ptrs the header parsing will fail as the pointers will compare to
                    if key == "sec_ptrs" {
                        for sect_ptr in val.split(",") {
                            let (header_title, ptr) = {
                                let pair = sect_ptr.split(":").collect::<Vec<&str>>();
                                if pair.len() != 2 {
                                    return Err(Errors::InvalidSectionLoadLength);
                                }
                                let ptr: usize = match usize::from_str(pair[1]) {
                                    Ok(v) => v,
                                    _ => return Err(Errors::InvalidPtr),
                                };
                                (pair[0], ptr)
                            };
                            header.sction_pointers.push((header_title.to_string(), ptr));
                            if let Some(ref headerattr) = header_size {
                                if !headerattr.check_sections(&header.sction_pointers) {
                                    return Err(Errors::InvalidSectionLoadLength);
                                }
                            };
                        }
                        count += 1;
                    }
                    if key == "pay_length" {
                        match FromStr::from_str(val) {
                            Ok(val) => header.payload_length = val,
                            _ => return Err(Errors::InvalidHeaders),
                        }
                        count += 1;
                    }
                }
                if count != 4 {
                    return Err(Errors::InvalidHeaders);
                }

                let mut ptr_vals = Vec::new();
                // if any ptrs points ahead of stated payload lent
                for (_, ptr) in header.sction_pointers.iter() {
                    if *ptr > header.payload_length as usize {
                        return Err(Errors::SectionPointerOutOfBound);
                    }
                    if ptr_vals.contains(ptr) {
                        return Err(Errors::InvalidHeaders);
                    }
                    ptr_vals.push(*ptr);
                }
            }
        }
        Ok(header)
    }

    /// sorts section pointers from the last to first, the last section pointer, whose value is greatest, will appear first in the list       
    /// Fails if two sections have the same pointer value
    pub fn sort_section_pointers(pointers: &Vec<(String, usize)>) -> Option<Vec<(String, usize)>> {
        let mut indices: Vec<usize> = Vec::new();
        for ptr in pointers.iter() {
            if indices.contains(&ptr.1) {
                return None;
            }
            indices.push(ptr.1);
        }
        indices.sort();
        indices.reverse();
        let mut arranged: Vec<(String, usize)> = Vec::new();
        for new_arr in indices {
            for ptr in pointers.iter() {
                if ptr.1 == new_arr {
                    arranged.push(ptr.clone());
                    break;
                }
            }
        }
        Some(arranged)
    }

    /// will try to read headers from a string payload without caring about its size.
    pub fn read_headers_from(str: &str) -> Result<RequestHeaders, Errors> {
        Self::read_headers_stem(str, None)
    }
    /// tries to constructs a header from a refrence to the built request cached underneath.
    /// An attacker might send a header that might be too long to parse and can cause lag request parsing.
    /// Please configure the header sizes as expected from a requests header a header that the one cofigured will cause failure of header parsing and return an error.
    pub fn read_headers(&self, header_size: HeaderAttributes) -> Result<RequestHeaders, Errors> {
        Ok(Self::read_headers_stem(
            &self.ref_if_built()?.payload,
            Some(header_size),
        )?)
    }
    /// parses sections from a str payload, of the length stated in the header, infering sections from the sction pointers in the header.
    /// Returns the sections from the last to the first.
    pub fn read_sections_from_raw_descending(
        str: &str,
        header: &RequestHeaders,
    ) -> Result<Vec<Section>, Errors> {
        let mut sections: Vec<Section> = Vec::new();
        let mut slice = str
            .split_at_checked(header.payload_length as usize)
            .ok_or(Errors::InvalidSectionLoadLength)?
            .0;
        for (head, at) in
            Self::sort_section_pointers(&header.sction_pointers).ok_or(Errors::InvalidHeaders)?
        {
            let (pending, this_sect) = slice
                .split_at_checked(at)
                .ok_or(Errors::SectionPointerOutOfBound)?;
            slice = pending;
            sections.push(Section(head.to_string(), this_sect.to_string()));
        }
        Ok(sections)
    }
    /// Tryies to parse the underlying BuiltRequest,string payload, into a ParsedRequest returning a mutable refrence to the underlying now initialized ParsedRequest variant if successfull.
    /// This function returns an error if this instance is not a BuiltRequest variant of this enum among other constraints.
    pub fn parse_load(
        &mut self,
        header_size: HeaderAttributes,
    ) -> Result<&mut ParsedRequest, Errors> {
        let headers = self.read_headers(header_size)?;
        let sections = Self::read_sections_from_raw_descending(
            self.ref_if_built()?
                .payload
                .split_once("\n")
                .ok_or(Errors::InvalidHeaders)?
                .1,
            &headers,
        )?;
        *self = Self::ParsedRequest(ParsedRequest::new_with(headers, sections));
        self.get_if_parsing()
    }
    fn parse_sections_pointers(sct_ptrs: &Vec<(String, usize)>) -> String {
        if sct_ptrs.len() == 0 {
            // no sections
            return ":0".to_string();
        }
        sct_ptrs
            .iter()
            .map(|ptr| format!("{}:{}", ptr.0, ptr.1))
            .collect::<Vec<String>>()
            .join(",")
    }

    fn sect_len(sects: &Vec<Section>) -> usize {
        let mut len: usize = 0;
        for sct in sects {
            len += sct.1.len()
        }
        len
    }
    fn structure_sections(scts: &Vec<Section>) -> String {
        let mut accumulate = String::new();
        for sct in scts {
            accumulate += &sct.1
        }
        accumulate
    }

    /// Consumes this state machine returning a Builtrequest. If the variant is already a BuiltRequest variant it itself is returned.
    pub fn build(self) -> BuiltRequest {
        match self {
            Request::ParsedRequest(ParsedRequest {
                headers,
                sections,
                pay_len,
            }) => {
                let sections_ = if let Some(sect) = sections {
                    sect
                } else {
                    Vec::new()
                };
                BuiltRequest {
                    payload: format!(
                        " req : {} ; tags : {} ; sec_ptrs : {} ; pay_length : {} \n{}",
                        headers.request_type,
                        headers.tags.join(",").replace(" ", ""),
                        Self::parse_sections_pointers(&headers.sction_pointers),
                        Self::sect_len(&sections_),
                        Self::structure_sections(&sections_)
                    ),
                }
            }
            Request::BuiltRequest(req) => req,
        }
    }
}

#[allow(unused)]
#[derive(Clone)]
pub struct HeaderAttributes {
    /// the entire size of the payload and number of sections to allow
    sizes: (usize, usize),
}
impl Default for HeaderAttributes {
    fn default() -> Self {
        Self::medium()
    }
}
#[allow(unused)]
impl HeaderAttributes {
    /// chacks wether a given strings length is <= the header size
    pub fn fits(&self, str: &String) -> bool {
        str.len() <= self.sizes.0
    }

    /// Checks the number of sections
    pub fn check_sections(&self, sects: &Vec<(String, usize)>) -> bool {
        self.sizes.1 >= sects.len()
    }

    /// for header sizes <= 150 bytes long and 5 sections max . `Recommended`
    pub fn small() -> Self {
        Self { sizes: (150, 5) }
    }
    pub fn medium() -> Self {
        Self { sizes: (300, 10) }
    }
    /// I dont know how many tags you're planning to recieve but this allows a header sizes of <= 500 bytes
    pub fn large() -> Self {
        Self { sizes: (500, 20) }
    }

    /// for sizes that the developer thought were not important. Alows customization of header sizes and number of sections
    pub fn knock_youself_out(size: usize, number_of_sections: usize) -> Self {
        Self {
            sizes: (size, number_of_sections),
        }
    }
}

/// A struct that holds a section header and section
#[derive(Debug, Clone)]
#[allow(unused)]
pub struct Section(pub String, pub String);

/// Makes sure all request from this factory bear the same request_type.
#[allow(unused)]
pub struct RequestFactory {
    req_type: String,
    default_sections: Option<Vec<Section>>,
}

#[allow(unused)]
impl RequestFactory {
    pub fn new(req_type: impl Debug, default_sections: Option<Vec<Section>>) -> Self {
        RequestFactory {
            req_type: format!("{:?}", req_type),
            default_sections,
        }
    }
    /// gets a normal request with the sections given and request type set earlier
    pub fn get_request(&self, sections: Vec<Section>) -> Request {
        let mut request: Request = Request::construct(self.req_type.clone());
        let parsing = request.get_if_parsing().unwrap();
        for Section(head, sect) in sections {
            parsing.add_section(&head, sect);
        }
        request
    }
    pub fn get_built_request(&self, sections: Vec<Section>) -> BuiltRequest {
        self.get_request(sections).build()
    }
    pub fn get_request_with_default_sections(&self) -> Request {
        match &self.default_sections {
            None => self.get_request(Vec::new()),
            Some(sects) => self.get_request(sects.clone()),
        }
    }
    pub fn get_built_request_with_default_sections(&self) -> BuiltRequest {
        self.get_request_with_default_sections().build()
    }
}

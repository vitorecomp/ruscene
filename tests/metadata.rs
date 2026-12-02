//! End-to-end tests for the index metadata layer: field infos and segment info
//! written into a [`Directory`] behind a codec header and CRC footer.

use ruscene::codecs::{
    FOOTER_LENGTH, check_footer, check_index_header, write_footer, write_index_header,
};
use ruscene::index::{
    DocValuesType, FieldInfo, FieldInfos, IndexOptions, SEGMENT_INFO_CODEC, SEGMENT_INFO_VERSION,
    SegmentInfo,
};
use ruscene::store::{
    ChecksumIndexInput, ChecksumIndexOutput, Directory, IOContext, IndexOutput, RamDirectory,
};
use ruscene::util::constants::ID_LENGTH;

const FIELD_INFOS_CODEC: &str = "RusceneFieldInfos";

fn sample_field_infos() -> FieldInfos {
    let mut title = FieldInfo::new("title", 0, IndexOptions::DocsAndFreqsAndPositions);
    title.set_doc_values_type(DocValuesType::Sorted).unwrap();
    title.put_attribute("ruscene.codec", "test");

    let mut body = FieldInfo::new("body", 1, IndexOptions::DocsAndFreqs);
    body.set_store_term_vectors().unwrap();

    FieldInfos::new(vec![title, body]).unwrap()
}

#[test]
fn field_infos_survive_a_codec_framed_roundtrip() {
    let directory = RamDirectory::new();
    let id = [0x5Au8; ID_LENGTH];
    let infos = sample_field_infos();

    {
        let mut output = ChecksumIndexOutput::new(
            directory
                .create_output("_0.fnm", IOContext::DEFAULT)
                .unwrap(),
        );
        write_index_header(&mut output, FIELD_INFOS_CODEC, 1, &id, "").unwrap();
        infos.write(&mut output).unwrap();
        write_footer(&mut output).unwrap();
        output.close().unwrap();
    }

    let mut input =
        ChecksumIndexInput::new(directory.open_input("_0.fnm", IOContext::DEFAULT).unwrap());
    let version = check_index_header(&mut input, FIELD_INFOS_CODEC, 1, 1, &id, "").unwrap();
    assert_eq!(version, 1);
    let read = FieldInfos::read(&mut input).unwrap();
    check_footer(&mut input).unwrap();

    assert_eq!(read.as_slice(), infos.as_slice());
    let title = read.field_info("title").unwrap();
    assert_eq!(title.doc_values_type(), DocValuesType::Sorted);
    assert_eq!(title.attribute("ruscene.codec"), Some("test"));
    assert!(read.field_info("body").unwrap().has_term_vectors());
}

#[test]
fn segment_info_survives_a_codec_framed_roundtrip() {
    let directory = RamDirectory::new();
    let id = [0x11u8; ID_LENGTH];

    let mut info = SegmentInfo::new("_0", 1234, [0x22u8; ID_LENGTH]);
    info.set_use_compound_file(true);
    info.set_files(
        ["_0.cfs".to_string(), "_0.si".to_string()]
            .into_iter()
            .collect(),
    );

    {
        let mut output = ChecksumIndexOutput::new(
            directory
                .create_output("_0.si", IOContext::DEFAULT)
                .unwrap(),
        );
        write_index_header(
            &mut output,
            SEGMENT_INFO_CODEC,
            SEGMENT_INFO_VERSION,
            &id,
            "seg",
        )
        .unwrap();
        info.write(&mut output).unwrap();
        write_footer(&mut output).unwrap();
        output.close().unwrap();
    }

    let mut input =
        ChecksumIndexInput::new(directory.open_input("_0.si", IOContext::DEFAULT).unwrap());
    check_index_header(
        &mut input,
        SEGMENT_INFO_CODEC,
        SEGMENT_INFO_VERSION,
        SEGMENT_INFO_VERSION,
        &id,
        "seg",
    )
    .unwrap();
    let mut read = SegmentInfo::read(&mut input).unwrap();
    check_footer(&mut input).unwrap();

    // Name, id and the per-commit fields live outside the `.si` payload.
    read.set_name(info.name());
    read.set_id(*info.id());
    read.set_sci_id(*info.sci_id());
    read.set_del_gen(info.del_gen());
    read.set_del_count(info.del_count());
    assert_eq!(read, info);
}

#[test]
fn corruption_is_caught_by_the_footer() {
    let directory = RamDirectory::new();
    let id = [0u8; ID_LENGTH];
    let infos = sample_field_infos();

    {
        let mut output = ChecksumIndexOutput::new(
            directory
                .create_output("_0.fnm", IOContext::DEFAULT)
                .unwrap(),
        );
        write_index_header(&mut output, FIELD_INFOS_CODEC, 1, &id, "").unwrap();
        infos.write(&mut output).unwrap();
        write_footer(&mut output).unwrap();
        output.close().unwrap();
    }

    // Flip the last payload byte, leaving the footer intact.
    let length = directory.file_length("_0.fnm").unwrap();
    let mut bytes = vec![0u8; length as usize];
    {
        let mut raw = directory.open_input("_0.fnm", IOContext::DEFAULT).unwrap();
        raw.read_bytes(&mut bytes).unwrap();
    }
    let corrupt_at = length as usize - FOOTER_LENGTH as usize - 1;
    bytes[corrupt_at] ^= 0xFF;
    {
        let mut raw = directory
            .create_output("_0.fnm", IOContext::DEFAULT)
            .unwrap();
        raw.write_bytes(&bytes).unwrap();
        raw.close().unwrap();
    }

    let mut input =
        ChecksumIndexInput::new(directory.open_input("_0.fnm", IOContext::DEFAULT).unwrap());
    check_index_header(&mut input, FIELD_INFOS_CODEC, 1, 1, &id, "").unwrap();
    let read = FieldInfos::read(&mut input);
    // The corruption may surface while decoding the payload or at the footer.
    if read.is_ok() {
        assert!(check_footer(&mut input).is_err());
    }
}

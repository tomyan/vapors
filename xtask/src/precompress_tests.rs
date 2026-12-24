use std::io::Read as _;

use super::*;

fn scratch(name: &str) -> crate::scratch::Scratch {
    let dir = crate::scratch::dir(&format!("precompress-{name}"));
    std::fs::create_dir_all(dir.join("sub")).expect("dir");
    dir
}

#[test]
fn each_page_file_gets_a_brotli_and_a_gzip_copy_that_decode_to_it() {
    // Given
    let dir = scratch("decode");
    let text = "touché ".repeat(500);
    std::fs::write(dir.join("sub/page.js"), &text).expect("write");

    // When
    let done = precompress(&dir).expect("precompress");

    // Then
    assert_eq!(done.len(), 1, "{done:?}");
    let br = std::fs::read(dir.join("sub/page.js.br")).expect("br");
    let mut from_br = String::new();
    brotli::Decompressor::new(br.as_slice(), 4096)
        .read_to_string(&mut from_br)
        .expect("brotli");
    let gz = std::fs::read(dir.join("sub/page.js.gz")).expect("gz");
    let mut from_gz = String::new();
    flate2::read::GzDecoder::new(gz.as_slice())
        .read_to_string(&mut from_gz)
        .expect("gzip");
    assert_eq!(
        (from_br.as_str(), from_gz.as_str()),
        (text.as_str(), text.as_str())
    );
    assert!(
        done[0].brotli < done[0].bytes && done[0].gzip < done[0].bytes,
        "{done:?}"
    );
}

#[test]
fn images_and_compressed_copies_are_left_alone() {
    // Given
    let dir = scratch("skip");
    std::fs::write(dir.join("icon.png"), b"png").expect("write");
    std::fs::write(dir.join("page.js.br"), b"br").expect("write");

    // When
    let done = precompress(&dir).expect("precompress");

    // Then
    assert!(done.is_empty(), "{done:?}");
    assert!(!dir.join("icon.png.br").exists());
    assert!(!dir.join("page.js.br.br").exists());
}

#[test]
fn an_unreadable_directory_is_refused_naming_it() {
    let missing = std::env::temp_dir().join("xtask-precompress-no-such-dir");
    let refusal = precompress(&missing).expect_err("refused");
    assert!(
        refusal.contains("xtask-precompress-no-such-dir"),
        "{refusal}"
    );
}

/// A sink that refuses every write. A few bytes of input give the
/// compressor no output until the stream is finished, so its first write,
/// and so its refusal, comes from the finish.
struct RefusingSink;

impl std::io::Write for RefusingSink {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("sink refused the write"))
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn unbrotli(compressed: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    brotli::Decompressor::new(compressed, 4096)
        .read_to_end(&mut out)
        .expect("brotli");
    out
}

#[test]
fn a_sink_that_fails_when_the_stream_is_finished_fails_the_compression() {
    // Given: the premise that the input alone writes nothing to the sink
    let bytes = b"hello";
    let mut unfinished =
        brotli::CompressorWriter::new(RefusingSink, 1 << 16, BROTLI_QUALITY, BROTLI_WINDOW);
    let before_finish = unfinished.write_all(bytes).map_err(|e| e.to_string());
    assert_eq!(
        before_finish,
        Ok(()),
        "the sink was written before the finish"
    );

    // When
    let refused = brotli_into(bytes, RefusingSink).err();

    // Then
    let message = refused.map(|e| e.to_string());
    assert_eq!(message.as_deref(), Some("sink refused the write"));
}

#[test]
fn empty_input_compresses_to_a_stream_that_decodes_to_nothing() {
    // When
    let compressed = brotli_of(b"").expect("brotli");

    // Then
    assert!(!compressed.is_empty(), "a finished stream has a header");
    assert_eq!(unbrotli(&compressed), b"");
}

#[test]
fn input_compresses_to_a_stream_that_decodes_to_it() {
    // Given
    let bytes = "touché ".repeat(500).into_bytes();

    // When
    let compressed = brotli_of(&bytes).expect("brotli");

    // Then
    assert_eq!(unbrotli(&compressed), bytes);
}

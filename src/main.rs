use std::fs;
use std::io::{self, Cursor, Read, Write};
use std::process::{Command, Stdio};
use alloc_stdlib::heap_alloc::WrapBox;
use brotli_decompressor::Decompressor;

const BUFFER_SIZE: usize = 1024;

fn main() {
    let dictionary = b"This is some test data to force backreferences at the end of the file".to_vec();

    fs::write("dictionary", &dictionary).unwrap();

    println!("Case 1: Raw data + dictionary fit exactly in window");
    let compressed = compress_with_window_filled(&dictionary, 22, 0).unwrap();
    decompress(compressed, dictionary.clone()).unwrap();
    println!("-> Success, as expected");

    println!("Case 2: They overstep by one 1 byte, but the dictionary is only referenced at the beginning");
    let compressed = compress_with_window_filled(&vec![b'x'; 32], 22, 0).unwrap();
    decompress(compressed, dictionary.clone()).unwrap();
    println!("-> Success, as expected");

    println!("Cae 3: They overstep by one byte, but the dictionary is used at the end");
    let compressed = compress_with_window_filled(&dictionary, 22, 1).unwrap();

    match decompress(compressed, dictionary.clone()) {
        Ok(_) => println!("-> Unexpected success"),
        Err(e) => println!("-> Failed as expected: {}", e),
    }
}

pub fn decompress(
    data: Vec<u8>,
    custom_dictionary: Vec<u8>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut decompressor = Decompressor::new_with_custom_dict(
        Cursor::new(data),
        BUFFER_SIZE,
        WrapBox::from(custom_dictionary),
    );

    let mut buffer = [0u8; BUFFER_SIZE];

    loop {
        match decompressor.read(&mut buffer) {
            Ok(0) => break,
            Ok(_) => continue,
            Err(e) => return Err(Box::new(e)),
        }
    }
    Ok(())
}

pub fn compress_with_window_filled(suffix: &[u8], lgwin: u32, extra_byte: usize) -> Result<Vec<u8>, io::Error> {

    // We want to create raw data exactly the size of the window (as defined by the spec) and optionally add additional characters to overstep the boundary.
    // We make room at the end to add the actual dictionary content, so can make sure that it gets referenced by the compressor at the end.
    let size = (1usize << lgwin) - 16 - suffix.len() + extra_byte;

    let mut input = vec![b'x'; size];
    input.extend_from_slice(suffix);

    // Call the native brotli cli with our content as well as the dictionary and pipe the compressed data back
    let mut child = Command::new("brotli")
        .arg("-f")
        .arg("-w").arg(lgwin.to_string())
        .arg("-c")
        .arg("-D").arg("dictionary")
        .stdout(Stdio::piped())
        .stdin(Stdio::piped())
        .spawn()?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(&input)?;
    }

    let mut compressed = Vec::new();
    if let Some(mut stdout) = child.stdout.take() {
        stdout.read_to_end(&mut compressed)?;
    }

    let status = child.wait()?;

    if !status.success() {
        eprintln!("brotli CLI failed");
        return Err(io::Error::new(io::ErrorKind::Other, "Brotli CLI failure"));
    }
    Ok(compressed)
}
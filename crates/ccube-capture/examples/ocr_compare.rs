//! Compare OCR output with the saliency filter off vs on, on a given PNG.
//! Usage: cargo run -p ccube-capture --example ocr_compare -- <image.png>
//! Toggle the filter via env: CCUBE_OCR_SALIENCY=0 (off) / unset (on).
//! OCR of provided image bytes needs no screen-recording permission.

fn main() {
    let path = std::env::args().nth(1).expect("usage: ocr_compare <image.png>");
    let bytes = std::fs::read(&path).expect("read image");
    let engine = ccube_capture::ocr::create_engine().expect("no OCR engine");
    let text = engine.extract_text(&bytes).expect("ocr");
    let saliency = std::env::var("CCUBE_OCR_SALIENCY").as_deref() != Ok("0");
    println!("--- saliency: {} | lines: {} | chars: {} ---",
        if saliency { "ON" } else { "OFF" },
        text.lines().count(),
        text.len());
    println!("{text}");
}

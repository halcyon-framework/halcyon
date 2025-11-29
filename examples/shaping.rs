//! RFC-HAL-065: Complex Text Shaping Example
//!
//! Demonstrates the unified rustybuzz shaping for complex scripts:
//! - Arabic (RTL, contextual forms)
//! - Hebrew (RTL)
//! - Latin (LTR, ligatures, kerning)
//!
//! Note: Rendering of complex scripts requires fonts that support them.
//! The default Inter font may not have glyphs for Arabic/Hebrew.

use halcyon::core::text_shaper::{ShapedCluster, TextDirection, TextShaper};
use std::sync::Arc;

fn main() {
    // Load Inter font
    let font_data: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
    let font_data = Arc::new(font_data.to_vec());

    let shaper = TextShaper::from_data(font_data).expect("Failed to create TextShaper");

    println!("=== RFC-HAL-065: Complex Text Shaping Demo ===\n");

    // Test 1: Latin text (LTR with kerning)
    println!("--- Latin Text (LTR) ---");
    let latin_text = "Hello, World!";
    let clusters = shaper.shape(latin_text, 16.0, 1.0, TextDirection::LeftToRight);
    print_clusters(latin_text, &clusters);

    // Test 2: Arabic text (RTL, contextual forms)
    println!("\n--- Arabic Text (RTL) ---");
    let arabic_text = "مرحبا بالعالم";
    let direction = TextDirection::detect(arabic_text);
    println!("Detected direction: {:?}", direction);
    let clusters = shaper.shape(arabic_text, 16.0, 1.0, direction);
    print_clusters(arabic_text, &clusters);

    // Test 3: Hebrew text (RTL)
    println!("\n--- Hebrew Text (RTL) ---");
    let hebrew_text = "שלום עולם";
    let direction = TextDirection::detect(hebrew_text);
    println!("Detected direction: {:?}", direction);
    let clusters = shaper.shape(hebrew_text, 16.0, 1.0, direction);
    print_clusters(hebrew_text, &clusters);

    // Test 4: Mixed LTR/RTL
    println!("\n--- Mixed Latin + Arabic ---");
    let mixed_text = "Hello مرحبا World";
    println!("Note: Mixed text requires bidi algorithm (UAX #9) for proper display");
    let clusters = shaper.shape_auto(mixed_text, 16.0, 1.0);
    print_clusters(mixed_text, &clusters);

    // Test 5: Text with ligatures (fi, fl)
    println!("\n--- Latin Ligatures (fi, fl) ---");
    let ligature_text = "office waffle";
    let clusters = shaper.shape_auto(ligature_text, 16.0, 1.0);
    print_clusters(ligature_text, &clusters);
    println!(
        "Note: {} chars -> {} glyphs (ligatures combine characters)",
        ligature_text.chars().count(),
        clusters.len()
    );

    // Test 6: Measure width
    println!("\n--- Text Measurement ---");
    let measure_text = "The quick brown fox";
    let width = shaper.measure_width(measure_text, 16.0, 1.0);
    println!("Text: \"{}\"", measure_text);
    println!("Width at 16px: {:.2}px", width);
    println!(
        "Width at 32px: {:.2}px",
        shaper.measure_width(measure_text, 32.0, 1.0)
    );

    // Test 7: Direction detection
    println!("\n--- Direction Detection ---");
    let test_strings = [
        "Hello",
        "مرحبا",
        "שלום",
        "123",
        "Hello مرحبا",
        "مرحبا Hello",
    ];
    for s in test_strings {
        let dir = TextDirection::detect(s);
        println!("\"{}\" -> {:?}", s, dir);
    }

    println!("\n=== Shaping Demo Complete ===");
}

fn print_clusters(text: &str, clusters: &[ShapedCluster]) {
    println!("Input: \"{}\"", text);
    println!("Clusters: {}", clusters.len());

    if clusters.is_empty() {
        println!("  (no glyphs - font may not support this script)");
        return;
    }

    let total_width: f32 = clusters.iter().map(|c| c.advance_phys).sum();
    println!("Total advance: {:.2}px", total_width);

    println!("  Glyph details:");
    for (i, c) in clusters.iter().enumerate() {
        println!(
            "    [{:2}] glyph_id={:4}, x_off={:6.2}, y_off={:6.2}, advance={:6.2}, cluster={}",
            i, c.glyph_id, c.x_offset_phys, c.y_offset_phys, c.advance_phys, c.cluster
        );
    }
}

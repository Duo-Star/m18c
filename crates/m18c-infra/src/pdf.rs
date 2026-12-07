//! Minimal image-only PDF writer (JPEG/DCTDecode, optional chapter outline).
//!
//! This deliberately avoids fonts and PDF layout engines: every page is one
//! full-page JPEG. That keeps CJK metadata out of the font pipeline and makes
//! output stable across platforms.

use std::io::Cursor;
use std::path::{Path, PathBuf};

use crate::JmError;

/// One chapter in a merged PDF.
#[derive(Debug, Clone)]
pub struct PdfChapter {
    pub title: String,
    pub images: Vec<PathBuf>,
}

/// Write an image-only PDF. Returns the file size in bytes.
pub fn write_pdf(
    output: &Path,
    document_title: &str,
    chapters: &[PdfChapter],
) -> Result<u64, JmError> {
    let mut pages = Vec::new();
    let mut outline = Vec::new();

    for (chapter_index, chapter) in chapters.iter().enumerate() {
        if chapter.images.is_empty() {
            continue;
        }
        let start_page = pages.len();
        outline.push((chapter.title.clone(), start_page));
        for path in &chapter.images {
            pages.push(encode_page(path)?);
            if chapter.images.is_empty() {
                break;
            }
        }
        tracing::debug!(
            chapter = chapter_index,
            pages = chapter.images.len(),
            "pdf chapter"
        );
    }

    if pages.is_empty() {
        return Err(JmError::Storage("nothing to export to PDF".to_owned()));
    }

    let page_start: usize = 5;
    let page_count = pages.len();
    let outline_start = page_start + page_count * 3;
    let max_object = if outline.is_empty() {
        outline_start - 1
    } else {
        outline_start + outline.len() - 1
    };

    let mut offsets = vec![0usize; max_object + 1];
    let mut body = Vec::new();
    body.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    let kids = (0..page_count)
        .map(|index| format!("{} 0 R", page_start + index * 3))
        .collect::<Vec<_>>()
        .join(" ");

    let outline_ref = if outline.is_empty() {
        String::new()
    } else {
        " /Outlines 3 0 R".to_owned()
    };

    write_object(
        &mut body,
        &mut offsets,
        1,
        format!("<< /Type /Catalog /Pages 2 0 R{outline_ref} >>"),
    );
    write_object(
        &mut body,
        &mut offsets,
        2,
        format!("<< /Type /Pages /Kids [{kids}] /Count {page_count} >>"),
    );

    if outline.is_empty() {
        write_object(
            &mut body,
            &mut offsets,
            3,
            "<< /Type /Outlines /Count 0 >>".to_owned(),
        );
    } else {
        let first = outline_start;
        let last = outline_start + outline.len() - 1;
        write_object(
            &mut body,
            &mut offsets,
            3,
            format!(
                "<< /Type /Outlines /First {first} 0 R /Last {last} 0 R /Count {} >>",
                outline.len()
            ),
        );
        for (index, (title, page_index)) in outline.iter().enumerate() {
            let object = outline_start + index;
            let prev = if index == 0 {
                String::new()
            } else {
                format!(" /Prev {} 0 R", object - 1)
            };
            let next = if index + 1 == outline.len() {
                String::new()
            } else {
                format!(" /Next {} 0 R", object + 1)
            };
            let page_object = page_start + page_index * 3;
            write_object(
                &mut body,
                &mut offsets,
                object,
                format!(
                    "<< /Title {} /Parent 3 0 R /Dest [{page_object} 0 R /Fit]{prev}{next} >>",
                    pdf_string(title)
                ),
            );
        }
    }

    write_object(
        &mut body,
        &mut offsets,
        4,
        format!(
            "<< /Title {} /Producer (m18c) /Creator (m18c) >>",
            pdf_string(document_title)
        ),
    );

    for (index, page) in pages.iter().enumerate() {
        let page_object = page_start + index * 3;
        let image_object = page_object + 1;
        let content_object = page_object + 2;

        write_object(
            &mut body,
            &mut offsets,
            page_object,
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] \
                 /Resources << /XObject << /Im0 {image_object} 0 R >> >> \
                 /Contents {content_object} 0 R >>",
                page.width, page.height
            ),
        );

        let image_offset_placeholder = body.len();
        offsets[image_object] = image_offset_placeholder;
        let color_space = if page.components == 1 {
            "/DeviceGray"
        } else {
            "/DeviceRGB"
        };
        body.extend_from_slice(
            format!(
                "{image_object} 0 obj\n<< /Type /XObject /Subtype /Image \
                 /Width {} /Height {} /ColorSpace {color_space} /BitsPerComponent 8 \
                 /Filter /DCTDecode /Length {} >>\nstream\n",
                page.width,
                page.height,
                page.jpeg.len()
            )
            .as_bytes(),
        );
        body.extend_from_slice(&page.jpeg);
        body.extend_from_slice(b"\nendstream\nendobj\n");

        let content = format!("q\n{} 0 0 {} 0 0 cm\n/Im0 Do\nQ\n", page.width, page.height);
        write_object(
            &mut body,
            &mut offsets,
            content_object,
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            ),
        );
    }

    let xref_offset = body.len();
    body.extend_from_slice(format!("xref\n0 {}\n", max_object + 1).as_bytes());
    body.extend_from_slice(b"0000000000 65535 f \n");
    for offset in offsets.iter().skip(1) {
        body.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    body.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R /Info 4 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n",
            max_object + 1
        )
        .as_bytes(),
    );

    std::fs::write(output, &body).map_err(io_error)?;
    Ok(u64::try_from(body.len()).unwrap_or(u64::MAX))
}

struct PdfPage {
    jpeg: Vec<u8>,
    width: u32,
    height: u32,
    components: u8,
}

fn encode_page(path: &Path) -> Result<PdfPage, JmError> {
    let bytes = std::fs::read(path).map_err(io_error)?;
    if let Some((width, height, components)) = jpeg_info(&bytes) {
        // Downloaded pages are already JPEG; embed them without a lossy
        // re-encode. This is much faster for multi-chapter PDF exports.
        if components == 1 || components == 3 {
            return Ok(PdfPage {
                jpeg: bytes,
                width,
                height,
                components,
            });
        }
    }

    let image = image::load_from_memory(&bytes)
        .map_err(|err| JmError::Image(err.to_string()))?
        .to_rgb8();
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return Err(JmError::Image(format!(
            "image has zero size: {}",
            path.display()
        )));
    }
    let mut jpeg = Vec::new();
    let mut cursor = Cursor::new(&mut jpeg);
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut cursor, 92);
    image::DynamicImage::ImageRgb8(image)
        .write_with_encoder(encoder)
        .map_err(|err| JmError::Image(err.to_string()))?;
    Ok(PdfPage {
        jpeg,
        width,
        height,
        components: 3,
    })
}

/// Read JPEG dimensions/components from the SOF marker.
fn jpeg_info(bytes: &[u8]) -> Option<(u32, u32, u8)> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return None;
    }
    let mut index = 2;
    while index + 3 < bytes.len() {
        if bytes[index] != 0xFF {
            index += 1;
            continue;
        }
        let marker = bytes[index + 1];
        index += 2;
        if marker == 0xD8 || marker == 0xD9 || marker == 0x01 {
            continue;
        }
        if index + 1 >= bytes.len() {
            return None;
        }
        let length = usize::from(u16::from_be_bytes([bytes[index], bytes[index + 1]]));
        if length < 2 || index + length > bytes.len() {
            return None;
        }
        let is_sof = matches!(
            marker,
            0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF
        );
        if is_sof {
            if length < 8 {
                return None;
            }
            let height = u32::from(u16::from_be_bytes([bytes[index + 3], bytes[index + 4]]));
            let width = u32::from(u16::from_be_bytes([bytes[index + 5], bytes[index + 6]]));
            let components = bytes[index + 7];
            return Some((width, height, components));
        }
        index += length;
    }
    None
}

fn write_object(body: &mut Vec<u8>, offsets: &mut [usize], object: usize, content: String) {
    offsets[object] = body.len();
    body.extend_from_slice(format!("{object} 0 obj\n{content}\nendobj\n").as_bytes());
}

fn pdf_string(value: &str) -> String {
    let mut output = String::from("<FEFF");
    for unit in value.encode_utf16() {
        output.push_str(&format!("{unit:04X}"));
    }
    output.push('>');
    output
}

fn io_error(err: std::io::Error) -> JmError {
    JmError::Storage(err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn writes_pdf_with_pages_and_outline() {
        let root = std::env::temp_dir().join(format!("m18c-pdf-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let page = root.join("page.jpg");
        let mut file = std::fs::File::create(&page).unwrap();
        file.write_all(&jpeg_fixture()).unwrap();
        drop(file);

        let output = root.join("out.pdf");
        let bytes = write_pdf(
            &output,
            "测试漫画",
            &[PdfChapter {
                title: "第1话".to_owned(),
                images: vec![page.clone(), page],
            }],
        )
        .unwrap();
        assert!(bytes > 0);
        let data = std::fs::read(&output).unwrap();
        assert!(data.starts_with(b"%PDF-1.4"));
        assert!(String::from_utf8_lossy(&data).contains("/Count 2"));
        assert!(String::from_utf8_lossy(&data).contains("DCTDecode"));

        let _ = std::fs::remove_dir_all(root);
    }

    fn jpeg_fixture() -> Vec<u8> {
        let mut output = Vec::new();
        let image = image::RgbImage::from_pixel(2, 2, image::Rgb([255, 255, 255]));
        let mut cursor = Cursor::new(&mut output);
        let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut cursor, 80);
        image::DynamicImage::ImageRgb8(image)
            .write_with_encoder(encoder)
            .unwrap();
        output
    }
}

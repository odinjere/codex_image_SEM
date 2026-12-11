use crate::image_processing::SemMetadata;

// Not wired into the commands yet; kept (and tested) for upcoming format detection.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct FormatInfo {
    pub format: String,
    pub extension: String,
}

#[allow(dead_code)]
pub fn detect_format(data: &[u8]) -> FormatInfo {
    if data.len() >= 4 && (&data[0..4] == b"II\x2A\x00" || &data[0..4] == b"MM\x00\x2A") {
        return FormatInfo {
            format: "TIFF".to_string(),
            extension: "tiff".to_string(),
        };
    }
    if data.len() >= 8 && &data[0..8] == b"\x89PNG\r\n\x1a\n" {
        return FormatInfo {
            format: "PNG".to_string(),
            extension: "png".to_string(),
        };
    }
    if data.len() >= 3 && &data[0..3] == b"\xFF\xD8\xFF" {
        return FormatInfo {
            format: "JPEG".to_string(),
            extension: "jpg".to_string(),
        };
    }
    if data.len() >= 4 {
        let magic_le = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
        if magic_le == 3 {
            return FormatInfo {
                format: "DM3".to_string(),
                extension: "dm3".to_string(),
            };
        }
        if magic_le == 4 {
            return FormatInfo {
                format: "DM4".to_string(),
                extension: "dm4".to_string(),
            };
        }
    }

    FormatInfo {
        format: "UNKNOWN".to_string(),
        extension: "bin".to_string(),
    }
}

/// Parse DM3 metadata from raw file bytes.
/// Returns None if parsing fails or tags aren't found (graceful degradation).
pub fn parse_dm3_metadata(data: &[u8]) -> Option<SemMetadata> {
    if data.len() < 16 {
        return None;
    }

    // DM3 header: version (4 bytes), byte order (4 bytes), tag count (4 bytes)
    let version = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
    if version != 3 {
        return None; // Not a DM3 file
    }

    let byte_order = &data[4..8];
    let little_endian = if byte_order == b"II\x00\x00" {
        true
    } else if byte_order == b"MM\x00\x00" {
        false
    } else {
        return None; // Invalid byte order
    };

    let tag_count = if little_endian {
        u32::from_le_bytes([data[8], data[9], data[10], data[11]])
    } else {
        u32::from_be_bytes([data[8], data[9], data[10], data[11]])
    };

    // Parse tags starting at offset 12
    let mut offset = 12;
    let mut voltage = None;
    let mut magnification = None;
    let mut working_distance = None;
    let mut pixel_size = None;
    let detector = None;
    let instrument = None;

    for _ in 0..tag_count {
        if offset + 12 > data.len() {
            break;
        }

        let tag_id = if little_endian {
            u16::from_le_bytes([data[offset], data[offset + 1]])
        } else {
            u16::from_be_bytes([data[offset], data[offset + 1]])
        };
        let tag_type = if little_endian {
            u16::from_le_bytes([data[offset + 2], data[offset + 3]])
        } else {
            u16::from_be_bytes([data[offset + 2], data[offset + 3]])
        };
        let count = if little_endian {
            u32::from_le_bytes([
                data[offset + 4],
                data[offset + 5],
                data[offset + 6],
                data[offset + 7],
            ])
        } else {
            u32::from_be_bytes([
                data[offset + 4],
                data[offset + 5],
                data[offset + 6],
                data[offset + 7],
            ])
        };
        let value_or_offset = if little_endian {
            u32::from_le_bytes([
                data[offset + 8],
                data[offset + 9],
                data[offset + 10],
                data[offset + 11],
            ])
        } else {
            u32::from_be_bytes([
                data[offset + 8],
                data[offset + 9],
                data[offset + 10],
                data[offset + 11],
            ])
        };

        // For now, we only handle simple value tags (not nested groups)
        // DM3 tag types: 2=short, 3=long, 4=unsigned, 5=float, 6=unknown, 7=byte, 8=string, 9=struct, 10=array, 11=char
        // We're interested in tags with known IDs
        match tag_id {
            0x0005 => {
                // Accelerating voltage (float)
                if tag_type == 5 && count == 1 {
                    voltage = Some(f32::from_bits(value_or_offset) as f64);
                }
            }
            0x0006 => {
                // Magnification (float)
                if tag_type == 5 && count == 1 {
                    magnification = Some(f32::from_bits(value_or_offset) as f64);
                }
            }
            0x0007 => {
                // Working distance (float)
                if tag_type == 5 && count == 1 {
                    working_distance = Some(f32::from_bits(value_or_offset) as f64);
                }
            }
            0x0008 => {
                // Pixel size (float)
                if tag_type == 5 && count == 1 {
                    pixel_size = Some(f32::from_bits(value_or_offset) as f64);
                }
            }
            _ => {
                // For nested tag groups (type == 10), we could parse recursively
                // For now, skip them
            }
        }

        offset += 12;
    }

    // Return SemMetadata with whatever we found
    Some(SemMetadata {
        accelerating_voltage: voltage,
        magnification,
        working_distance,
        pixel_size_nm: pixel_size,
        detector,
        instrument,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_dm3_header() {
        // DM3 header: version 3, byte order "II", tag count 0
        let mut data = vec![0u8; 16];
        data[0..4].copy_from_slice(&3u32.to_le_bytes());
        data[4..8].copy_from_slice(b"II\x00\x00");
        data[8..12].copy_from_slice(&0u32.to_le_bytes());
        let info = detect_format(&data);
        assert_eq!(info.format, "DM3");
        assert_eq!(info.extension, "dm3");
    }

    #[test]
    fn test_parse_dm3_metadata_invalid() {
        let data = vec![0u8; 16];
        assert!(parse_dm3_metadata(&data).is_none());
    }

    #[test]
    fn test_parse_dm3_metadata_valid_header() {
        // Valid DM3 header with zero tags
        let mut data = vec![0u8; 16];
        data[0..4].copy_from_slice(&3u32.to_le_bytes());
        data[4..8].copy_from_slice(b"II\x00\x00");
        data[8..12].copy_from_slice(&0u32.to_le_bytes());
        let result = parse_dm3_metadata(&data);
        assert!(result.is_some());
        let meta = result.unwrap();
        assert!(meta.accelerating_voltage.is_none());
    }

    // --- detect_format: all supported formats ---

    #[test]
    fn test_detect_format_png() {
        let data = b"\x89PNG\r\n\x1a\nrest";
        let info = detect_format(data);
        assert_eq!(info.format, "PNG");
        assert_eq!(info.extension, "png");
    }

    #[test]
    fn test_detect_format_jpeg() {
        let data = b"\xFF\xD8\xFF\xE0rest";
        let info = detect_format(data);
        assert_eq!(info.format, "JPEG");
        assert_eq!(info.extension, "jpg");
    }

    #[test]
    fn test_detect_format_tiff_le() {
        // Little-endian TIFF: "II" + 0x002A
        let mut data = vec![0u8; 16];
        data[0..2].copy_from_slice(b"II");
        data[2] = 0x2A;
        data[3] = 0x00;
        let info = detect_format(&data);
        assert_eq!(info.format, "TIFF");
        assert_eq!(info.extension, "tiff");
    }

    #[test]
    fn test_detect_format_tiff_be() {
        // Big-endian TIFF: "MM" + 0x002A
        let mut data = vec![0u8; 16];
        data[0..2].copy_from_slice(b"MM");
        data[2] = 0x00;
        data[3] = 0x2A;
        let info = detect_format(&data);
        assert_eq!(info.format, "TIFF");
        assert_eq!(info.extension, "tiff");
    }

    #[test]
    fn test_detect_format_dm4() {
        let data = 4u32.to_le_bytes();
        let info = detect_format(&data);
        assert_eq!(info.format, "DM4");
        assert_eq!(info.extension, "dm4");
    }

    #[test]
    fn test_detect_format_unknown() {
        let data = b"\x00\x01\x02\x03\x04";
        let info = detect_format(data);
        assert_eq!(info.format, "UNKNOWN");
        assert_eq!(info.extension, "bin");
    }

    // --- parse_dm3_metadata: malformed / edge cases ---

    #[test]
    fn test_parse_dm3_too_short() {
        assert!(parse_dm3_metadata(&[0u8; 8]).is_none());
    }

    #[test]
    fn test_parse_dm3_wrong_version() {
        let mut data = vec![0u8; 16];
        data[0..4].copy_from_slice(&4u32.to_le_bytes()); // version 4, not 3
        data[4..8].copy_from_slice(b"II\x00\x00");
        assert!(parse_dm3_metadata(&data).is_none());
    }

    #[test]
    fn test_parse_dm3_invalid_byte_order() {
        let mut data = vec![0u8; 16];
        data[0..4].copy_from_slice(&3u32.to_le_bytes());
        data[4..8].copy_from_slice(b"XX\x00\x00"); // invalid byte order
        assert!(parse_dm3_metadata(&data).is_none());
    }

    #[test]
    fn test_parse_dm3_big_endian_header() {
        let mut data = vec![0u8; 24];
        data[0..4].copy_from_slice(&3u32.to_le_bytes()); // version always LE
        data[4..8].copy_from_slice(b"MM\x00\x00"); // big-endian byte order
        data[8..12].copy_from_slice(&1u32.to_be_bytes()); // 1 tag, BE
                                                          // Tag 0x0005 (voltage), type 5 (float), count 1, value = 20000.0 as f32 bits
        let val_bits = 20000.0f32.to_bits().to_be_bytes();
        data[12..14].copy_from_slice(&0x0005u16.to_be_bytes());
        data[14..16].copy_from_slice(&5u16.to_be_bytes()); // type = float
        data[16..20].copy_from_slice(&1u32.to_be_bytes()); // count = 1
        data[20..24].copy_from_slice(&val_bits);

        let result = parse_dm3_metadata(&data);
        assert!(result.is_some());
        let meta = result.unwrap();
        assert!(meta.accelerating_voltage.is_some());
        assert!((meta.accelerating_voltage.unwrap() - 20000.0).abs() < 1.0);
    }

    #[test]
    fn test_parse_dm3_with_tag_values() {
        // Little-endian DM3 with 4 tags: voltage, magnification, WD, pixel size
        let mut data = vec![0u8; 12 + 4 * 12]; // header + 4 tags
        data[0..4].copy_from_slice(&3u32.to_le_bytes());
        data[4..8].copy_from_slice(b"II\x00\x00");
        data[8..12].copy_from_slice(&4u32.to_le_bytes()); // 4 tags

        let tags: &[(u16, f32)] = &[
            (0x0005, 30000.0), // voltage
            (0x0006, 5000.0),  // magnification
            (0x0007, 10.0),    // working distance
            (0x0008, 0.5),     // pixel size
        ];

        for (i, &(tag_id, val)) in tags.iter().enumerate() {
            let base = 12 + i * 12;
            let val_bits = val.to_bits();
            data[base..base + 2].copy_from_slice(&tag_id.to_le_bytes());
            data[base + 2..base + 4].copy_from_slice(&5u16.to_le_bytes()); // type = float
            data[base + 4..base + 8].copy_from_slice(&1u32.to_le_bytes()); // count = 1
            data[base + 8..base + 12].copy_from_slice(&val_bits.to_le_bytes());
        }

        let result = parse_dm3_metadata(&data);
        assert!(result.is_some());
        let meta = result.unwrap();
        assert!((meta.accelerating_voltage.unwrap() - 30000.0).abs() < 1.0);
        assert!((meta.magnification.unwrap() - 5000.0).abs() < 1.0);
        assert!((meta.working_distance.unwrap() - 10.0).abs() < 0.1);
        assert!((meta.pixel_size_nm.unwrap() - 0.5).abs() < 0.01);
    }
}

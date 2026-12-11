use serde::{Deserialize, Serialize};

/// RFC 4180 CSV field escaping.
pub fn csv_quote(field: &str) -> String {
    if field.contains(',') || field.contains('"') || field.contains('\n') {
        let escaped = field.replace('"', "\"\"");
        format!("\"{}\"", escaped)
    } else {
        field.to_string()
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct CalibrationScale {
    pub nm_per_pixel: f64,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct MeasurementResult {
    pub value: f64,
    pub unit: String,
    pub pixel_value: f64,
    pub calibration_applied: bool,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct AreaResult {
    pub area_pixels: f64,
    pub area_nm2: Option<f64>,
    pub perimeter_pixels: f64,
    pub perimeter_nm: Option<f64>,
    pub centroid: Point,
    pub bounding_box: BoundingBox,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct BoundingBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[tauri::command]
pub fn measure_distance(
    p1: Point,
    p2: Point,
    calibration: Option<CalibrationScale>,
) -> Result<MeasurementResult, String> {
    let dx = p2.x - p1.x;
    let dy = p2.y - p1.y;
    let pixel_value = (dx * dx + dy * dy).sqrt();

    if let Some(c) = calibration {
        let nm_value = pixel_value * c.nm_per_pixel;
        let (value, unit) = if nm_value >= 1_000_000.0 {
            (nm_value / 1_000_000.0, "mm")
        } else if nm_value >= 1_000.0 {
            (nm_value / 1_000.0, "μm")
        } else {
            (nm_value, "nm")
        };
        Ok(MeasurementResult {
            value,
            unit: unit.to_string(),
            pixel_value,
            calibration_applied: true,
        })
    } else {
        Ok(MeasurementResult {
            value: pixel_value,
            unit: "px".to_string(),
            pixel_value,
            calibration_applied: false,
        })
    }
}

#[tauri::command]
pub fn measure_area(
    points: Vec<Point>,
    calibration: Option<CalibrationScale>,
) -> Result<AreaResult, String> {
    if points.len() < 3 {
        return Err("Area measurement requires at least 3 points".to_string());
    }

    let n = points.len();
    let mut shoelace = 0.0;
    let mut perimeter = 0.0;
    let mut sum_x = 0.0;
    let mut sum_y = 0.0;

    let mut min_x = f64::MAX;
    let mut min_y = f64::MAX;
    let mut max_x = f64::MIN;
    let mut max_y = f64::MIN;

    for i in 0..n {
        let j = (i + 1) % n;
        shoelace += points[i].x * points[j].y - points[j].x * points[i].y;

        let dx = points[j].x - points[i].x;
        let dy = points[j].y - points[i].y;
        perimeter += (dx * dx + dy * dy).sqrt();

        sum_x += points[i].x;
        sum_y += points[i].y;
        min_x = min_x.min(points[i].x);
        min_y = min_y.min(points[i].y);
        max_x = max_x.max(points[i].x);
        max_y = max_y.max(points[i].y);
    }

    let area_pixels = shoelace.abs() / 2.0;
    let centroid = Point {
        x: sum_x / n as f64,
        y: sum_y / n as f64,
    };

    let (area_nm2, perimeter_nm) = if let Some(c) = calibration {
        (
            Some(area_pixels * c.nm_per_pixel * c.nm_per_pixel),
            Some(perimeter * c.nm_per_pixel),
        )
    } else {
        (None, None)
    };

    Ok(AreaResult {
        area_pixels,
        area_nm2,
        perimeter_pixels: perimeter,
        perimeter_nm,
        centroid,
        bounding_box: BoundingBox {
            x: min_x,
            y: min_y,
            width: max_x - min_x,
            height: max_y - min_y,
        },
    })
}

#[tauri::command]
pub fn measure_angle(p1: Point, p2: Point, p3: Point) -> Result<f64, String> {
    let v1x = p1.x - p2.x;
    let v1y = p1.y - p2.y;
    let v2x = p3.x - p2.x;
    let v2y = p3.y - p2.y;

    let mag1 = (v1x * v1x + v1y * v1y).sqrt();
    let mag2 = (v2x * v2x + v2y * v2y).sqrt();
    if mag1 == 0.0 || mag2 == 0.0 {
        return Err("Cannot compute angle with zero-length segment".to_string());
    }

    let dot = v1x * v2x + v1y * v2y;
    let cos_angle = (dot / (mag1 * mag2)).clamp(-1.0, 1.0);
    Ok(cos_angle.acos().to_degrees())
}

#[tauri::command]
pub fn export_measurements_csv(
    measurements: Vec<serde_json::Value>,
    output_path: String,
) -> Result<(), String> {
    let mut csv = String::from("id,type,value,unit,pixel_value,calibration_applied\n");

    for m in measurements {
        let id = m.get("id").and_then(|v| v.as_str()).unwrap_or("");
        let ty = m.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let value = m.get("value").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let unit = m.get("unit").and_then(|v| v.as_str()).unwrap_or("");
        let pixel_value = m
            .get("pixelValue")
            .or_else(|| m.get("pixel_value"))
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let calibration_applied = m
            .get("calibrationApplied")
            .or_else(|| m.get("calibration_applied"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        // Apply RFC 4180 escaping to string fields
        let escaped_id = csv_quote(id);
        let escaped_ty = csv_quote(ty);
        let escaped_unit = csv_quote(unit);

        csv.push_str(&format!(
            "{},{},{},{},{},{}\n",
            escaped_id, escaped_ty, value, escaped_unit, pixel_value, calibration_applied
        ));
    }

    std::fs::write(output_path, csv).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_csv_quote_no_special_chars() {
        assert_eq!(csv_quote("hello"), "hello");
        assert_eq!(csv_quote("42"), "42");
        assert_eq!(csv_quote(""), "");
    }

    #[test]
    fn test_csv_quote_with_comma() {
        assert_eq!(csv_quote("length,mm"), "\"length,mm\"");
    }

    #[test]
    fn test_csv_quote_with_quote() {
        assert_eq!(csv_quote("say \"hello\""), "\"say \"\"hello\"\"\"");
    }

    #[test]
    fn test_csv_quote_with_newline() {
        assert_eq!(csv_quote("line1\nline2"), "\"line1\nline2\"");
    }

    #[test]
    fn test_csv_quote_with_multiple_special_chars() {
        assert_eq!(csv_quote("a,b\"c"), "\"a,b\"\"c\"");
    }

    #[test]
    fn test_export_measurements_csv_special_characters() {
        use std::fs;
        let dir = std::env::temp_dir().join("sem_test_csv");
        let _ = fs::create_dir_all(&dir);
        let csv_path = dir.join("test_export.csv");

        let measurements = vec![
            serde_json::json!({
                "id": "dist,1",
                "type": "distance",
                "value": 42.5,
                "unit": "μm",
                "pixelValue": 100.0,
                "calibrationApplied": true
            }),
            serde_json::json!({
                "id": "area\"2",
                "type": "area",
                "value": 1024.0,
                "unit": "nm²",
                "pixelValue": 256.0,
                "calibrationApplied": false
            }),
        ];

        export_measurements_csv(measurements, csv_path.to_str().unwrap().to_string()).unwrap();

        let content = fs::read_to_string(&csv_path).unwrap();
        assert!(
            content.contains("\"dist,1\""),
            "comma in id should be quoted"
        );
        assert!(
            content.contains("\"area\"\"2\""),
            "quote in id should be escaped"
        );
        assert!(
            content.contains("42.5"),
            "numeric values should pass through"
        );
        assert!(content.contains("μm"), "unicode unit should pass through");

        let _ = fs::remove_dir_all(&dir);
    }
}

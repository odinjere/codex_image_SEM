mod formats;
mod image_processing;
mod measurements;
mod particles;

use image_processing::*;
use measurements::*;
use particles::*;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            load_image,
            get_image_metadata,
            open_image,
            adjust_contrast,
            adjust_brightness,
            apply_histogram_equalization,
            get_histogram,
            measure_distance,
            measure_area,
            measure_angle,
            export_measurements_csv,
            detect_particles,
            count_particles,
            export_image,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

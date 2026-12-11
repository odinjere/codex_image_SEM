# SEM Viewer

Aplicación de escritorio de código abierto para visualización y análisis básico de imágenes de microscopía electrónica de barrido (SEM), construida con **Tauri v2 + Rust + TypeScript vanilla**. Pensada como alternativa liviana a Fiji/ImageJ para flujos de trabajo de microscopía electrónica.

## Stack

- `@tauri-apps/cli` `^2.13.0`
- `@tauri-apps/api` `^2.13.0`
- `@tauri-apps/plugin-dialog` `^2.9.0`
- `tauri` `2`
- `tauri-build` `2`
- `tauri-plugin-dialog` `2`
- `vite` `^5.2.0`
- `typescript` `^5.4.0`
- `vitest` `^4.1.10`
- `image` `0.25` (TIFF/PNG/JPEG)
- `rayon` `1.8`
- `serde` `1.0` + `derive`
- `serde_json` `1.0`

## Características principales

- Apertura unificada de imágenes SEM en escala de grises (TIFF/PNG/JPEG/DM3) con una sola llamada (`open_image`) que devuelve píxeles y metadata.
- Lectura de metadata DM3 (Gatan) y de metadata básica de imagen.
- Zoom y pan sobre canvas, con caché de renderizado mediante `OffscreenCanvas`.
- Histograma, ajuste de contraste (mín/máx, gamma) y ecualización de histograma.
- Deshacer (undo) de los ajustes de imagen (hasta 10 pasos).
- Herramientas de medición con unidades reales cuando hay calibración (nm/px):
  - distancia
  - área de polígono
  - ángulo
- Detección y conteo de partículas por umbral + componentes conectados (4-connectivity), en paralelo con `rayon`.
- Exportación de mediciones a CSV (con escape correcto de campos).
- Exportación de imagen procesada (PNG/TIFF/JPEG).

## Estructura del proyecto

```text
sem-viewer/
├── package.json
├── vite.config.ts
├── vitest.config.ts
├── tsconfig.json
├── src/                        # Frontend TypeScript (raíz de Vite)
│   ├── index.html              — Layout de la UI
│   ├── styles.css
│   ├── main.ts                 — Orquestación de la app y eventos
│   ├── core/
│   │   └── tauri-bridge.ts     — Wrappers tipados de invoke() y diálogos
│   ├── ui/
│   │   ├── canvas.ts           — Render de imagen + overlays
│   │   └── histogram.ts        — Widget interactivo de histograma
│   └── types/
│       └── index.ts            — Tipos compartidos
└── src-tauri/                  # Backend Rust
    ├── build.rs
    ├── Cargo.toml
    ├── tauri.conf.json         — Configuración Tauri v2
    ├── capabilities/
    │   └── default.json        — Permisos de la ventana principal
    ├── icons/
    └── src/
        ├── main.rs             — Punto de entrada (llama a sem_viewer_lib::run)
        ├── lib.rs              — Builder de Tauri y registro de comandos
        ├── image_processing.rs — Carga, contraste, histograma, ecualización
        ├── measurements.rs     — Distancia, área, ángulo, exportación CSV
        ├── particles.rs        — Detección y análisis de partículas
        └── formats.rs          — Detección de formato y parser DM3
```

## Requisitos

### Linux (Ubuntu/Debian)

```bash
sudo apt update
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

### macOS

```bash
xcode-select --install
```

### Windows

- Instalar [Visual Studio C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/).
- Instalar [WebView2](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) (ya viene incluido en Windows 10/11 recientes).

### Toolchains

- Node.js 18+
- Rust (stable)

Instalación de Rust (si no está instalado):

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

## Instalación

Desde la carpeta `sem-viewer/`:

```bash
npm install
```

## Desarrollo

```bash
npm run tauri dev
```

Esto inicia Vite en desarrollo y la ventana de escritorio Tauri con hot-reload.

## Tests y verificación

```bash
# Frontend
npm test
npm run build

# Backend (desde src-tauri/)
cargo test
cargo clippy --all-targets -- -D warnings
```

## Build de producción

```bash
npm run tauri build
```

## Notas de compatibilidad (Tauri v2)

- Imports JS de Tauri v2:
  - `invoke` desde `@tauri-apps/api/core`
  - `open` / `save` desde `@tauri-apps/plugin-dialog`
- Los diálogos requieren el plugin `tauri-plugin-dialog`, registrado en `src-tauri/src/lib.rs`.
- Los permisos se declaran en `src-tauri/capabilities/default.json`. Solo se otorgan `core:default`, `dialog:allow-open` y `dialog:allow-save`: la lectura y escritura de archivos la hacen los comandos Rust, por lo que el frontend no necesita permisos de `fs` ni de `shell`. Si se agrega una API de frontend nueva, hay que sumar su permiso ahí.
- `Uint8Array` debe convertirse con `Array.from(...)` antes de `invoke`.
- Parámetros opcionales hacia Rust (`Option<T>`) deben enviarse como `null` cuando no existan (no `undefined`).

## Flujo básico de uso

1. Abrir imagen (`Open`).
2. Explorar con pan/zoom en canvas.
3. Ajustar contraste desde histograma y gamma.
4. Medir distancia/área/ángulo con las herramientas de la barra.
5. Ejecutar detección de partículas desde el panel `Particles`.
6. Exportar resultados (CSV o imagen procesada).

## Cómo extender

El código está organizado en módulos para facilitar cambios acotados:

- Nuevo tipo de medición → `measurements.rs` + `main.ts`.
- Nuevo formato de imagen → `formats.rs` + `tauri-bridge.ts`.
- Nuevo panel de UI → sección en `index.html` + manejo en `main.ts`.

## Roadmap

### v0.2

- [ ] Overlay de barra de escala (detectada desde la metadata SEM)
- [ ] Perfil de línea (intensidad a lo largo de un trazo)
- [ ] Vista de comparación de múltiples imágenes
- [ ] Asistente de calibración (nm/px a partir de una barra de escala conocida)

### v0.3

- [ ] Parser binario completo de DM3/DM4
- [ ] Visualización de TIFF de 16 bits (con tone mapping)
- [ ] Procesamiento por lotes (medir todas las imágenes de una carpeta)

### v0.4

- [ ] Visor de espectros EDS/EDX
- [ ] LUTs de falso color (viridis, plasma, etc.)
- [ ] Navegación de stacks de imágenes / series Z

## Estado

Versión `0.1.0`.

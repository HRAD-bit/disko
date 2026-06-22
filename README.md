# 💽 disko

Gestor de espacio en disco para la terminal (TUI), escrito en Rust.
Muestra el uso de tus discos, un explorador de carpetas navegable estilo `ncdu`
y un desglose por tipo de archivo estilo macOS.

## Características

- **💽 Dashboard de discos** — uso por disco físico con gráficas de % coloreadas
  (verde / amarillo / rojo). Deduplica subvolúmenes btrfs para mostrar cada disco
  físico una sola vez.
- **🗂 Explorador de carpetas** — navega tu árbol de directorios ordenado por
  tamaño, con escaneo paralelo en segundo plano y caché por carpeta.
- **🧩 Desglose por tipo** — clasifica los archivos en categorías (videos,
  imágenes, audio, documentos, comprimidos, código, binarios, cachés, otros)
  con una barra apilada y leyenda.

## Instalación

Requiere [Rust](https://rustup.rs).

```sh
git clone https://github.com/HRAD-bit/disko.git
cd disko
cargo install --path .
```

Esto instala el binario `disko` en `~/.cargo/bin`.

## Uso

```sh
disko                # abre el TUI interactivo
disko <ruta>         # abre el explorador en una carpeta concreta

# Modos no interactivos (para scripting):
disko --list         # lista los discos físicos
disko --scan <ruta>  # lista las carpetas/archivos más grandes
disko --types <ruta> # muestra el desglose por tipo de archivo
```

### Controles

| Tecla | Acción |
|-------|--------|
| `Tab` / `1` `2` `3` | Cambiar de pestaña |
| `↑ ↓` (o `j` `k`) | Mover selección |
| `Enter` / `→` | Entrar a la carpeta |
| `←` / `Backspace` | Subir al directorio padre |
| `s` | Cambiar orden (tamaño ↔ nombre) |
| `r` | Refrescar / reescanear |
| `q` | Salir |

## Licencia

MIT

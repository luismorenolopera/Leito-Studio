<p align="center"><img src="recursos/leito-256.png" width="160" alt="Leito, un gato atigrado naranja con audífonos"></p>

# Leito Studio

Un estudio para hacer música, escrito en Rust. Se trabaja con patrones, piano roll, arreglo y mezclador.
Todos los sonidos los calcula el programa: no trae ni descarga grabaciones de nadie.

**[Guía con tutoriales interactivos](https://luismorenolopera.github.io/Leito-Studio/)** · **[Descargar para Windows y Linux](https://github.com/luismorenolopera/Leito-Studio/releases/latest)**

## Instalarlo

En Windows 10 u 11, descarga el **instalador** (no pide permisos de administrador) o el ZIP **portable**. Como el programa no tiene firma digital, Windows puede avisar que protegió tu PC: **Más información → Ejecutar de todas formas**.

### En Linux

Hace falta un procesador de 64 bits (x86-64) y una distribución de 2022 o más nueva.

| Archivo | Para | Cómo |
| --- | --- | --- |
| `.deb` | Debian 12, Ubuntu 22.04, Mint 21 o más nuevas | `sudo apt install ./leito-studio_*_amd64.deb` |
| `.AppImage` | Cualquier distribución | Dale permiso de ejecución y doble clic |
| `.tar.gz` | Cualquier distribución, sin sudo | Descomprime y ejecuta `./instalar.sh` |

## Compilarlo

Con [Rust](https://rustup.rs) instalado: `cargo build --release`. En Linux instala antes `libasound2-dev` y `pkg-config`; en Windows no hace falta nada más.
Para armar los paquetes de Linux: `bash empaquetar/linux.sh`.

Abre con la canción de ejemplo *Río de madrugada*: Espacio para oírla.
En **Archivo → Ejemplos** hay más: *Neón en la Oriental* (house), *Páramo a 174* (drum and bass), *Despacio se suelta* (pop, con letra para cantar), *Marea magenta* (synthwave de tráiler), *Niebla en el embalse* (cumbia lenta) y *Estepa de neón* (tecno con canto de garganta de El Leito Lama), *Gato de lata* (house con voces de Leito Robot). *Niebla* usa el sinte gratuito Surge XT: si no está instalado, solo suena su percusión.

## Hacer una canción

1. **Archivo → Nuevo con batería básica**.
2. En **Canales** (abajo), haz clic en los cuadros para armar el ritmo. Con el modo **Patrón** se repite mientras lo editas.
3. Elige un canal y pulsa **Piano** (F7) para escribir su melodía. Hay escalas, acordes, arpegios y rasgueo.
4. Crea más patrones con **+** y ponlos en el **Arreglo** (F5) con un clic.
5. En el **Mezclador** (F9), elige una pista y agrégale efectos en el panel derecho.
6. **Archivo → Exportar** saca la canción en WAV, entera o por pistas separadas.

## Qué trae

- 6 instrumentos: sintetizador, campana FM, cuerda pulsada, órgano, percusión y muestras WAV. 38 sonidos listos.
- Plugins VST2 y VST3 de 64 bits, como instrumentos y como efectos.
- **El Leito Lama**, un plugin propio: un gato que canta, con vocales, sílabas y canto de garganta.
- **Leito Robot**, otro plugin propio: le cargas una grabación de tu voz y la canta con sonido de máquina, una palabra por nota.
- 12 efectos: 17 pistas de mezcla con 6 efectos cada una, envíos, grupos y compresión lateral.
- Automatización: clic derecho sobre una perilla y dibuja la curva.
- Grabación de notas con el teclado del computador o un teclado MIDI.
- Grabación de guitarra, voz o cualquier entrada de audio, alineada con la canción.
- Compatible con la pedalera Valeton GP-150: graba con efectos y en seco a la vez, reamplifica y le cambia los patches.
- Mapa de conexiones: en Linux une equipos y programas arrastrando cables, como en qpwgraph.
- Importar y exportar MIDI. Los proyectos se guardan en archivos `.leito`; los `.guacha` de versiones anteriores se siguen abriendo.

## Plugins VST

1. En la pestaña **Plugins** (izquierda), pulsa **Buscar plugins**. Mira en las carpetas donde los ponen los instaladores y en `Documentos/Plugins VST`; con **Más → Agregar carpeta** sumas otras.
2. Pulsa **+**: un instrumento queda en un canal nuevo y un efecto en la pista elegida. También están en **+ Canal** y en **+ Agregar efecto**, y puedes soltar un `.vst3`, un `.dll` (Windows) o un `.so` (Linux) sobre la ventana.
3. A la derecha, **Abrir ventana** muestra los controles del plugin. Debajo están sus parámetros: arrastra para moverlos y clic derecho para automatizarlos.

En Linux hacen falta las versiones para Linux de los plugins, y sus ventanas necesitan X11 o XWayland.

Los ajustes de cada plugin se guardan dentro del proyecto. Si falta uno, el proyecto abre igual y conserva sus ajustes.
Cada archivo se examina en un proceso aparte, así que uno dañado no tumba la búsqueda. Una vez cargado sí corre dentro del programa: si se cae, se cierra todo. Guarda seguido.

## El Leito Lama

Viene con el programa: está en la pestaña **Plugins**, en **Instrumentos**. Pulsa **+** y luego **Abrir ventana**.

- **La tabla:** arrastra para que cante. De lado cambia la nota y de arriba abajo la vocal.
- **Garganta:** baja una octava y deja silbando un armónico, que se escoge con la vocal. Con **Sílabas** en cero, la melodía del silbo se dibuja automatizando **Vocal**.
- **Sílabas:** cuánto cambia de vocal en cada nota. **Deslizar:** cuánto tarda en llegar a la siguiente. **Cabeza:** de voz honda a voz aguda.
- Doble clic en una perilla la devuelve a su valor.

Es un VST3 de una sola voz, así que también sirve en otros programas: copia `El Leito Lama.vst3` a tu carpeta de plugins.

## Leito Robot

También viene con el programa, en **Plugins → Instrumentos**. Suena sin cargar nada, con una voz inventada; para usar la tuya:

1. Graba tu voz con **Audio → Grabar** (F8), o con cualquier programa que guarde WAV. Dila normal, sin cantar y con las palabras separadas.
2. En la ventana de Leito Robot pulsa **Cargar voz…**. La parte en palabras; si junta dos o corta una, usa **+ Trozos** y **− Trozos**. Toca un trozo para oírlo.
3. Escribe notas en el piano. Cada nota dice la palabra siguiente en ese tono, y un acorde la dice en coro. Al volver a empezar la canción se vuelve a la primera.

- **Palabra:** en *Siguiente* avanza sola; con un número dice siempre esa. Se puede automatizar.
- **Velocidad:** qué tan rápido habla. **Cabeza:** de voz grande a voz pequeña. **Deslizar:** cuánto tarda en llegar a la nota.
- **Grosor:** desafina varias voces entre sí. **Aire:** cuánto se oyen la «s» y la «t». **Brillo:** más agudos.

El proyecto guarda dónde está la grabación, no una copia: no la muevas ni la borres. Lee WAV de hasta un minuto. El ejemplo *Gato de lata* está hecho con este plugin.

## Grabar audio

Pulsa **Audio** arriba, elige la **Entrada** y pulsa **Grabar** (F8). La canción suena desde la posición actual; al terminar, la toma queda en el arreglo y como WAV en `Documentos/Leito Studio/Grabaciones`. El atraso de los equipos se descuenta solo; si hace falta, corrígelo con **Adelantar**. No hay monitoreo por el programa: óyete por la interfaz o la pedalera.

### Con la Valeton GP-150

Conéctala por USB antes de abrir **Audio**, con **GLOBAL → USB Settings → USB Mode** en **Normal**. Elígela como salida y como entrada.

- **Con efectos y en seco a la vez:** pon **REC Mode** L y R en **Dry** y marca *Guardar también la señal seca*. La seca queda silenciada en su propio canal.
- **Reamplificar:** elige el canal con la guitarra seca, pon otro patch y pulsa *Pasar por la pedalera*.
- **Patches y efectos:** el panel cambia de patch, prende y apaga módulos y mueve volumen y expresión. También puede seguir el tempo de la canción y cambiar de patch en los compases que digas.

En Linux con PipeWire, **Conexiones → Cablear la GP-150** la conecta entera sin quitársela a los demás programas.

Está hecho con el manual del firmware 1.0.5 y probado con una pedalera simulada, todavía no con una de verdad. Los pedales de la GP-150 no controlan el programa: su manual no indica que mande MIDI al computador.

## Conexiones

La pestaña **Conexiones** (F10) muestra qué suena por dónde. En Linux es el mapa completo de PipeWire y MIDI: arrastra de un puerto a otro para unirlos, y quita un cable con clic derecho. **Guardar en el proyecto** recuerda las conexiones de audio de Leito Studio y las rehace al abrirlo. Usa `pw-dump` y `pw-link`, que vienen con PipeWire (en Debian y Ubuntu, el paquete `pipewire-bin`); para cablear la GP-150 también hace falta `pipewire-alsa`.

En Windows solo muestra las conexiones de Leito Studio, porque el sistema no permite unir unos programas con otros.

## Atajos

| Tecla | Hace |
| --- | --- |
| Espacio | Tocar o parar |
| F5, F7 | Arreglo, piano |
| F6, F9 | Canales, mezclador |
| F10 | Conexiones |
| F8 | Grabar la entrada de audio, o terminar |
| Z a M, Q a P | Tocar notas (RePág y AvPág cambian la octava) |
| Clic, clic derecho | Poner, borrar |
| Ctrl + arrastrar | Seleccionar varios |
| Ctrl + C, X, V, D, A | Copiar, cortar, pegar, duplicar, todo |
| Ctrl + Z, Ctrl + Y | Deshacer, rehacer |
| Rueda, Mayús + rueda, Ctrl + rueda | Desplazar, de lado, acercar |
| Mayús + arrastrar en la regla | Repetir una región |

## Lo que no hace

- No carga plugins de 32 bits, ni CLAP o AU.
- No compensa el atraso de los plugins que lo tienen (el panel lo muestra).
- No les manda a los plugins pedal, rueda de tono ni entrada lateral.
- Solo lee y escribe audio WAV, no MP3.
- No deja oír la entrada a través del programa mientras grabas.
- No estira el audio al cambiar el tempo.

## Probarlo

```
cargo test --release
cargo test --release velocidad -- --ignored
target/release/leito-studio --robot CARPETA
```

Lo primero prueba el motor de audio y lo segundo mide su velocidad (va aparte para que las otras pruebas no la alteren). Lo tercero abre la ventana, la maneja con clics simulados y deja capturas en la carpeta (que debe existir).

Las pruebas de plugins compilan dos propios, en `plugins-prueba`. Con plugins instalados: `LEITO_PLUGINS=carpeta cargo test --release instalados -- --ignored --nocapture`. El robot también prueba los propios si se le da una carpeta con ellos: `--robot CARPETA PLUGINS`.

También exporta sin abrir ventana: `leito-studio --exportar cancion.leito salida.wav`.

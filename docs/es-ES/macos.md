# OpenPhotos para macOS

Especificación de implementación · Referencia visual [Windows 1.1.0](https://github.com/ej3mpl0/openPhotos/tree/v1.1.0) · **Apple Silicon e Intel desde la primera versión** · [Implementación en desarrollo](https://github.com/ej3mpl0/openPhotos/pull/1)

**Decisión recomendada.** Mantener en Rust las reglas del visor, la geometría, los iconos y las acciones. Usar Swift y AppKit para la ventana, Image I/O para las fotos y AVFoundation para los vídeos. Las dos plataformas dibujarán la misma interfaz a partir de las mismas instrucciones. El usuario podrá abrir archivos directamente desde Finder sin importarlos a una fototeca.

El primer hito es abrir una foto de 24 MP en un Mac con Apple Silicon y en un Mac Intel, reproducir exactamente el visor de Windows y medir cuánto tarda en verse y cuánta memoria retiene. Si ese recorrido ya resulta caro, corregirlo antes de construir la galería o los editores.

[Arquitecturas](#1-qué-compartir-y-qué-implementar-en-mac) · [Diseño](#2-contrato-visual-11) · [Interacciones](#3-interacciones-que-deben-sobrevivir-al-port) · [Multimedia](#4-recorrido-de-los-archivos-y-coste-de-cada-operación) · [Permisos](#5-finder-permisos-y-seguridad-de-los-originales) · [Mediciones](#6-cómo-demostrar-que-consume-menos) · [Compilación](#7-compilación-y-distribución-para-las-dos-arquitecturas) · [Entrega](#8-orden-de-ejecución-y-criterios-de-entrega)

| Visor | Reproductor |
| --- | --- |
| [![Visor de fotos de Windows](../images/01-viewer.jpg)](../images/01-viewer.jpg) | [![Reproductor de Windows](../images/05-video.jpg)](../images/05-video.jpg) |
| [Dibujo](../images/11-draw.jpg) · [Recorte](../images/04-crop.jpg) · [Comparación](../images/03-compare.jpg) | [Velocidad](../images/09-speed.jpg) · [Recorte de vídeo](../images/10-trim.jpg) |

También forman parte de la referencia [Inicio](../images/06-home.jpg), [Galería](../images/02-gallery.jpg), la [guía de uso](guide.md) y los [cambios de 1.1.0](../releases/1.1.0.md). La interfaz de la aplicación sigue en inglés. Este documento está en español.

## 1. Qué compartir y qué implementar en Mac

Las dos ediciones de macOS tendrán la misma versión, interfaz, funciones y política de actualizaciones. La propuesta inicial fija **macOS 14 Sonoma** como mínimo común. Confirmar el mínimo en [equipos compatibles](https://support.apple.com/es-es/105113) al fijar las versiones de Xcode y del SDK.

| Descarga obligatoria | Arquitectura de Xcode | Destino de Rust | Equipo de prueba mínimo propuesto |
| --- | --- | --- | --- |
| `OpenPhotos-<versión>-macOS-AppleSilicon.dmg` | `arm64` | `aarch64-apple-darwin` | MacBook Air M1 de 8 GB |
| `OpenPhotos-<versión>-macOS-Intel.dmg` | `x86_64` | `x86_64-apple-darwin` | MacBook Pro Intel de 13 pulgadas de 2019 con gráfica integrada |

Ofrecer los dos DMG por separado para ahorrar espacio. Generar además una aplicación **Universal 2** si se desea una descarga única. Mantener el mismo identificador de aplicación y los mismos datos al pasar de una edición a otra. Comprobar la actualización en ambos sentidos entre la edición nativa y la universal.

El [paquete de la raíz](../../Cargo.toml), [build.rs](../../build.rs) y [main.rs](../../src/main.rs) pertenecen a Windows. Mantener `openphotos` como paquete predeterminado y usar `-p` para elegir las bibliotecas portables en Mac. La [guía del repositorio](../../AGENTS.md) delimita los cambios y las publicaciones de cada sistema.

| Componente propuesto | Responsabilidad | Punto de partida real |
| --- | --- | --- |
| `crates/openphotos-core` | Estado, acciones, zoom, giro, recorte, trazos, historial, velocidades y selección temporal | [Geometría](../../src/geometry.rs), [recorte](../../src/app/crop.rs), [edición](../../src/app/photo.rs), [tinta](../../src/render/ink.rs), [vídeo](../../src/app/playback.rs), [intervalo](../../src/media/trim.rs) |
| `openphotos-core::ui` | Producir medidas, colores, textos, trazados, áreas pulsables y orden de foco para ambos sistemas | [Layout, Action y Hit](../../src/ui/mod.rs), [iconos](../../src/ui/icon.rs), [visor](../../src/ui/viewer.rs), [controles](../../src/ui/playback.rs) |
| `crates/openphotos-ffi` | Biblioteca estática Rust con interfaz C pequeña, versionada y comprobable desde Swift | Nueva capa entre el núcleo y la aplicación Mac |
| `macos/OpenPhotos/` | AppKit, entrada, accesibilidad, ficheros, decodificación, reproducción y exportación | Equivalentes nativos de [ventana](../../src/window.rs), [dibujo](../../src/render.rs), [catálogo](../../src/catalog.rs) y [cargas](../../src/media/depot.rs) |

### Frontera entre Rust y Swift

1. Extraer primero `geometry`. Separar luego el modelo de `Stroke` del dibujo Direct2D, `Range` del exportador y `Layout::new` del objeto `App`. Pasar una estructura de estado pequeña. Windows debe consumir las mismas funciones extraídas desde el primer cambio.
2. Una acción entra por la ventana. El núcleo devuelve cambios de estado y peticiones como cargar un archivo, buscar una posición o guardar una copia. Swift ejecuta esas peticiones y devuelve resultados con identificador de archivo, revisión y generación. Descartar respuestas obsoletas aunque la cancelación llegue tarde.
3. Enviar por lote los comandos de dibujo y los controles interactivos cuando cambie la vista. Mantener `CGImage`, reproductor, texturas y URL autorizadas en Mac. Por la interfaz C solo viajan identificadores, medidas, texto y datos pequeños. Agrupar también las muestras del lápiz.
4. Definir tipos de ancho fijo, manejadores opacos, longitudes, códigos de error y una función de liberación por cada resultado propiedad de Rust. Ningún puntero prestado sobrevive a su llamada. Validar entradas y evitar que un `panic` cruce la [frontera C](https://doc.rust-lang.org/nomicon/ffi.html). El perfil Release actual usa `panic = "abort"`. Tratar los fallos de lectura y decodificación como errores recuperables. Probar el cierre con trabajo pendiente.
5. Serializar las mutaciones del visor en `MainActor`. Sacar del hilo principal la lectura, el listado de carpetas, la preparación de píxeles y la exportación. Actualizar solo las regiones dañadas. Un vídeo debe poder avanzar sin reconstruir el resto de la ventana por fotograma.

AppKit permite controlar la posición de cada elemento y conservar los mecanismos nativos de ventana. Rehacer cada pantalla en SwiftUI duplicaría las reglas visuales. Evitar inicialmente WebView, un motor gráfico completo o códecs empaquetados. Probar Metal solo si el perfil identifica un coste de composición que Core Animation no resuelve y el prototipo mejora tiempo, memoria o consumo medidos.

## 2. Contrato visual 1:1

Para el mismo tamaño lógico, escala, estado y archivo, las dos aplicaciones deben generar las mismas cajas, iconos, colores, zonas de clic y acciones. Medir desde la esquina superior izquierda del contenido, con `y` hacia abajo. Un DIP de Windows equivale a un punto de AppKit **para el diseño**. Convertir a píxeles de la superficie al final y recalcular al [cambiar de escala de pantalla](https://developer.apple.com/documentation/appkit/nswindow/backingscalefactor). Evitar aplicar la escala dos veces.

### Ventana y controles

Usar una [NSWindow redimensionable](https://developer.apple.com/documentation/appkit/nswindow/stylemask-swift.struct/fullsizecontentview) con [título transparente](https://developer.apple.com/documentation/appkit/nswindow/titlebarappearstransparent) y una [NSView con capas](https://developer.apple.com/documentation/appkit/nsview/wantslayer). Dibujar el contenido hasta el borde superior. Para cumplir el 1:1, ocultar los tres botones estándar dentro de la ventana y conservar los de OpenPhotos a la derecha. Vincularlos con minimizar, ampliar/restaurar y cerrar de AppKit. Ampliar y entrar en pantalla completa son acciones distintas.

Mantener el menú del sistema, los diálogos de abrir y guardar, las sombras exteriores y los permisos propios de macOS. El área vacía de la cabecera mueve la ventana. Reservar los cuatro lados y las cuatro esquinas al redimensionado nativo. Probar cada uno con el ratón, también tras restaurar la ventana. En pantalla completa respetar la zona segura de monitores con recorte.

| Elemento | Medidas y reglas en puntos |
| --- | --- |
| Ventana | Inicio 1260 × 840, limitado al 93 % del ancho y al 92 % del alto útiles. Mínimo 550 × 385. Restaurar los límites guardados dentro de una pantalla conectada. |
| Cabecera | Alto 52. Marca grande solo en Inicio. En el visor, Home, abrir y Edit o Trim a la izquierda. Nombre centrado en la ventana mientras quepa entre los controles. Papelera, corazón, información, más y controles de ventana a la derecha. Compactar cuando el ancho sea menor de 820. |
| Botones | Zona habitual 34 × 34, icono de 19. El corazón marcado se rellena en turquesa. Al pasar el puntero crece a 21 sin fondo cuadrado. Conservar indicador de foco de teclado. |
| Foto | Pie de 54. Vista compacta por debajo de 780. Mostrar el texto Rotate desde 900 y las dimensiones desde 980. Conservar la flecha de giro de 1.1.0. |
| Vídeo | Pie de 74. Barra de tiempo desde `x = 22` hasta `ancho − 22`. Volumen y tiempo a la izquierda, con accesos de navegación desde 735 de ancho. Retroceder 10 s, Play de 40 × 40 y avanzar 10 s en el centro, separados 55 entre centros. Repetir, velocidad de 74 × 32 y pantalla completa a la derecha. |
| Editores | Draw y Crop usan pie de 62. Solo Draw pasa a 103 por debajo de 1020. Trim usa 118 con una pista de 44 y márgenes de 36. |
| Tira e información | Tira de 78 si está activa, hay varios archivos y el alto alcanza 500, fuera de edición y pantalla completa. Panel lateral de `clamp(0,32 × ancho, 244, 312)`, fuera de edición. |
| Comparación y galería | Foto fija a la izquierda, divisor de 1 y resto para la derecha. Galería con margen de 26 y huecos de 12. La cuadrícula empieza en `y = 162` desde 860 de ancho y en `197` por debajo. |

Usar la [paleta original](../../src/ui/mod.rs) en sRGB. Fondo `#101316`, lienzo `#090B0D`, barras `#171B1F`, panel `#1C2126`, texto `#F4F7F8`, texto secundario `#99A5AF`, acento `#74E7D6`, texto sobre acento `#092A28` y aviso `#FF9287`. Compartir los trazados de los iconos y las variantes de pulsado, selección, reposo y puntero.

**Límite tipográfico.** [Windows usa Segoe UI Variable y Consolas](../../src/render.rs). [Microsoft restringe el uso de Segoe UI Variable fuera de Windows](https://learn.microsoft.com/en-us/typography/fonts/font-faq). Evitar redistribuir las fuentes del sistema. Usar la fuente de sistema de AppKit y su variante monoespaciada para tiempos, calibradas con [Core Text](https://developer.apple.com/documentation/coretext). Guardar en el núcleo los anchos reservados para etiquetas y tiempos que cambian la distribución. Calibrar pesos y líneas base. Comprobar que aparecen los mismos controles al pasar de `9:59` a `10:00` y de `59:59` a `1:00:00`. La forma exacta de cada letra puede variar. Si se exige el mismo tipo de letra, hará falta acordar una fuente con licencia común para ambas versiones y regenerar las referencias.

### Dos pruebas geométricas de referencia

Con imagen ya orientada de `W × H` píxeles, área útil de `a × b` puntos y escala de pantalla `s`, aplicar la fórmula de [View::scale](../../src/geometry.rs).

```text
zoom_ajustado = min(a × s / W, b × s / H, 1)
tamaño_en_puntos = (W × zoom / s, H × zoom / s)
```

En una ventana de **1260 × 840** sin tira ni panel, usar estas comprobaciones automáticas.

- **Foto de 1024 × 1024**. El área útil mide 1260 × 734. A 1× la foto ocupa 734 × 734 desde `(263, 52)` y marca 72 %. A 2× ocupa 512 × 512 puntos desde `(374, 163)` y marca 100 %. Al 100 % cada píxel de la imagen corresponde a uno de la superficie de dibujo.
- **Vídeo**. El pie comienza en `y = 766`. Los centros de los tres controles son `(575, 811)`, `(630, 811)` y `(685, 811)`. La zona de búsqueda mide 1216 × 20 desde `(22, 768)`. Comprobar tanto el dibujo como la acción al pulsar en esas posiciones.

## 3. Interacciones que deben sobrevivir al port

| Flujo | Prueba de aceptación |
| --- | --- |
| Inicio y catálogo | Abrir, arrastrar o pegar. Recorrer con flechas. `G` muestra la galería con búsqueda, filtros, orden y tamaño de miniatura. `T` alterna la tira, `A` marca favorito, `⌘L` abre favoritos e `I` muestra la información. Conservar ajustes, ayuda y presentación. |
| Visualización | Rueda y gesto de pinza amplían bajo el cursor. Arrastrar desplaza. `F` ajusta y `1` muestra al 100 %. `C` fija la izquierda y enlaza zoom y desplazamiento. `R` y `⇧R` giran en sentidos opuestos. |
| Edición de fotos | Edit o `⌘E` abre Draw. Conservar lápiz, subrayador, flecha, rectángulo, elipse, goma por trazo, ocho colores y grosor. Alternar con Crop sin perder marcas. Probar recorte libre, cuadrado, 4:3, 3:2 y 16:9. Girar conserva la alineación. `⌘Z` y `⇧⌘Z` deshacen y rehacen. Esc protege cambios pendientes. |
| Reproducción | Un clic alterna pausa. Dos clics rápidos alternan dos veces y **nunca** activan pantalla completa. El doble clic en fotos sí la activa. Las flechas laterales cambian de archivo. Los botones a ambos lados de Play buscan ±10 s. `⌘←` y `⌘→` buscan ±5 s fuera de los campos de texto. Minimizar pausa y restaurar respeta la pausa previa. |
| Velocidad | `V` abre un menú con 0.5×, 0.75×, 1× Normal, 1.25×, 1.5×, 1.75× y 2×. Selección directa por ratón o teclado. `⇧V` vuelve a 1×. Cambiar la velocidad con el vídeo pausado conserva la pausa. |
| Recorte de vídeo | Trim o `⌘E` abre la pista con 14 miniaturas. Arrastrar extremos, `I` y `O` para los límites, pasos de 0,1 s, Espacio para previsualizar, `0` para restablecer. Keep audio controla la pista de sonido. Esc cancela la exportación y permite seguir editando. |
| Pantalla completa | Botón, `F11` cuando esté disponible y `⌃⌘F`. Ocultar controles tras 2,1 s de inactividad en el visor. Al reaparecer se superponen sin cambiar la escala del archivo. Mantenerlos visibles al editar. |

Usar `⌘` para los atajos principales de la [guía](guide.md), incluido `⌘O` para abrir, `⇧⌘O` para una carpeta y `⌘S` para guardar. Conservar `⌘W` para cerrar y `⌘Q` para salir. Resolver primero menús, campos de texto y editor activo. En Trim, `I` marca el inicio aunque en el visor abra información. Mostrar los atajos reales de Mac en las ayudas. Exponer cada control dibujado como [elemento de accesibilidad](https://developer.apple.com/documentation/appkit/nsaccessibilityelement-swift.class) con nombre, rol, valor, posición y acción. Probar VoiceOver y navegación completa por teclado.

## 4. Recorrido de los archivos y coste de cada operación

### Decisiones para Apple Silicon e Intel

- **Apple Silicon**. Aprovechar la [memoria unificada](https://developer.apple.com/videos/play/wwdc2020/10686/) y comprobar en Instruments que mostrar una foto no genera copias completas en Rust, Swift y la GPU. Medir también con presión de memoria en el M1 de 8 GB.
- **Intel**. Probar con gráfica integrada y, si está disponible, con gráfica dedicada. Medir las transferencias de píxeles, la carga térmica tras varios minutos de vídeo y el consumo de la galería. Reducir primero la precarga si compite con el fotograma visible.
- **Ambos**. Elegir las optimizaciones por capacidad real del equipo. [VTIsHardwareDecodeSupported](https://developer.apple.com/documentation/videotoolbox/vtishardwaredecodesupported%28_%3A%29) orienta sobre el soporte de un códec. Verificar el perfil y la resolución del archivo concreto durante la reproducción antes de atribuir una mejora al hardware.

### Foto

1. Recibir la URL y comenzar la lectura prioritaria mientras se prepara la ventana. Leer dimensiones, orientación y perfil. Aplazar el listado completo, los detalles EXIF, el historial y la precarga hasta presentar la foto solicitada.
2. Crear la fuente Image I/O desde URL sin decodificar el original por adelantado. Pedir una [imagen reducida](https://developer.apple.com/documentation/imageio/cgimagesourcecreatethumbnailatindex%28_%3A_%3A_%3A%29) con `kCGImageSourceCreateThumbnailFromImageAlways`, `kCGImageSourceCreateThumbnailWithTransform`, `kCGImageSourceThumbnailMaxPixelSize` y `kCGImageSourceShouldCacheImmediately` en segundo plano. Calcular el lado máximo con el destino físico y conservar la orientación aplicada una sola vez. Comprobar la [memoria de la decodificación](https://developer.apple.com/videos/play/wwdc2018/416/) por formato.
3. Mostrar esa superficie en una capa. Un JPEG de 6000 × 4000 expandido a BGRA de 8 bits ocupa **91,6 MiB**. La superficie completa de 1260 × 734 puntos a 2× ocupa **14,1 MiB** en ese formato. Son tamaños de píxeles calculados, antes de alineación, copias, decodificador y memoria gráfica.
4. Mientras se amplía, transformar la superficie ya visible. Cuando se estabilice el gesto, pedir el detalle necesario. Verificar si el códec permite leer una región sin expandir toda la foto. Si obliga a decodificarla entera, limitar concurrencia y comprobar el pico antes de habilitar ese camino para archivos enormes. Conservar el perfil ICC y validar [Display P3](https://developer.apple.com/documentation/coregraphics/cgcolorspace/displayp3), transparencia y orientación reflejada.
5. Conservar trazos en coordenadas del original y compartir sus datos entre las 80 entradas de historial. Al guardar, aplicar orientación, giro, recorte y anotaciones a resolución de origen con la misma transformación que la vista. Escribir PNG o JPEG mediante [CGImageDestination](https://developer.apple.com/documentation/imageio/cgimagedestination). Comprobar el resultado a varios niveles de zoom.

### Galería, animaciones y memoria

- Empezar con una carga visible, una precarga cancelable y hasta dos tareas de miniaturas. Priorizar lo que se ve, limitar la cola y conservar únicamente el resultado vigente. Al navegar deprisa, suspender la precarga. Tomar como referencia [la cola actual](../../src/jobs.rs) y [sus límites de imagen](../../src/media/image.rs).
- La caché actual de Windows limita las fotos a 56 MiB y 8 entradas, y las miniaturas a 36 MiB y 480 entradas. Son topes independientes. En Mac empezar sin reservar esos bloques, medir el coste por superficie y desalojar las menos recientes. Ante presión de memoria, liberar primero precarga, miniaturas y detalle fuera de pantalla. Evitar una segunda colección de miniaturas en disco.
- Virtualizar la cuadrícula. Generar solo celdas visibles y un margen de una fila. Invalidar entradas al cambiar un archivo. En GIF y WebP animados, conservar el estado de composición necesario y una cola corta de fotogramas. Pausar al ocultar la ventana. En una foto estática debe cesar el redibujado.

### Vídeo

- Usar [AVPlayerLayer](https://developer.apple.com/documentation/avfoundation/avplayerlayer) y `AVPlayer` bajo la interfaz compartida. Actualizar solo el progreso visible con un observador periódico y retirarlo al cambiar de archivo. Agrupar búsquedas durante el arrastre y precisar el último destino al soltar. Cancelar observadores, miniaturas y tareas de la generación anterior.
- Crear las [miniaturas del vídeo](https://developer.apple.com/documentation/avfoundation/creating-images-from-a-video-asset) a tamaño de pista al entrar en Trim. Respetar la transformación de orientación. Representar tiempos mediante `CMTime` y `CMTimeRange` para soportar frecuencia variable.
- Exportar un MP4 independiente con vídeo H.264 y AAC opcional. Probar [AVAssetExportSession](https://developer.apple.com/documentation/avfoundation/avassetexportsession) con una composición que solo incluya las pistas elegidas. Verificar códecs, duración, orientación y sincronía. Si el ajuste disponible no cumple, usar `AVAssetReader` y [AVAssetWriter](https://developer.apple.com/documentation/avfoundation/avassetwriter) con configuración explícita. Probar cortes entre fotogramas clave y un vídeo vertical. El volumen, el silencio y la velocidad de reproducción nunca modifican la copia.

## 5. Finder, permisos y seguridad de los originales

- Registrar únicamente formatos comprobados en `Info.plist`. Recibir aperturas desde Finder tanto al arrancar como con la app abierta. Usar `NSOpenPanel`, `NSSavePanel`, `NSPasteboard` y `NSWorkspace`. Dejar la elección de app predeterminada al usuario.
- Diseñar desde el principio para [App Sandbox](https://developer.apple.com/documentation/security/accessing-files-from-the-macos-app-sandbox). Si solo se autorizó una foto, abrirla inmediatamente. Cuando se pida navegar por la carpeta, ofrecer **Open folder** con el directorio correspondiente. No bloquear la primera foto, importar archivos ni pedir acceso completo al disco.
- Conservar marcadores de seguridad solo para rutas que deban persistir. Equilibrar las llamadas a `startAccessingSecurityScopedResource` y `stopAccessingSecurityScopedResource` durante toda la lectura, reproducción o exportación. Renovar marcadores caducados. Permitir volver a elegir el archivo si cambió el permiso.
- Mantener la [política local](privacy.md). Sin cuentas, publicidad ni telemetría. Hasta ocho recientes, desactivables y borrables sin tocar favoritos. Proteger rutas y marcadores persistentes con [CryptoKit y una clave en el llavero](https://developer.apple.com/documentation/cryptokit/storing-cryptokit-keys-in-the-keychain). Si fallan las credenciales, conservar los datos existentes. Evitar rutas privadas en registros, capturas y mediciones.
- **Save a copy** siempre crea un archivo distinto. Rechazar el propio original, incluso a través de un alias o enlace. Escribir primero en un temporal autorizado, cerrar, validar y publicar el resultado. Limpiar al cancelar, fallar o quedarse sin disco. Probar también carpetas de solo lectura y unidades externas. Reservar la sustitución del original al giro confirmado fuera del editor, con [reemplazo seguro](https://developer.apple.com/documentation/foundation/filemanager/replaceitemat%28_%3Awithitemat%3Abackupitemname%3Aoptions%3A%29).
- Probar renombrar, revelar en Finder, enviar a la papelera con confirmación y restaurar durante la sesión cuando el sistema lo permita. Cubrir colisiones de nombre, Unicode, volúmenes sensibles a mayúsculas y retirada del disco durante la operación.

## 6. Cómo demostrar que consume menos

Medir **por separado en Apple Silicon e Intel**, siempre contra las aplicaciones de Apple en el mismo Mac. Las [mediciones de Windows](../benchmarks/README.md) sirven de antecedente metodológico. No hay resultados de macOS en esta especificación.

| Tarea comparable | Referencia | Qué se mide |
| --- | --- | --- |
| Abrir desde Finder un JPEG, PNG o HEIC local | [Vista Previa](https://support.apple.com/es-es/guide/preview/open-pdfs-and-images-prvw81f73d4e/mac) | Primera imagen reconocible, imagen nítida, zoom al 100 %, pico de memoria y memoria estable |
| Consultar con la barra espaciadora | [Vista Rápida](https://support.apple.com/es-es/guide/mac-help/mh14119/mac) | Tiempo percibido como referencia adicional, separado del lanzamiento de una aplicación |
| Navegar por 1000 fotos locales y abrir una ya disponible | [Fotos](https://support.apple.com/es-es/guide/photos/pht1ed9b966d/mac) | Primera cuadrícula útil, avance entre fotos, memoria tras 100 cambios y espacio que queda en disco |
| Reproducir y recortar el mismo MP4 | [QuickTime Player](https://support.apple.com/es-es/guide/quicktime-player/qtpf2115f6fd/mac) | Primer fotograma, búsqueda, fluidez, CPU, energía y tiempo de exportación con salida equivalente |

En Fotos, preparar una fototeca de prueba local sin sincronización y documentar si los originales están copiados o referenciados. Separar el coste inicial de importación del uso con la fototeca ya preparada. En vídeo, separar un corte sin recodificación de una exportación H.264. Si las condiciones o la calidad de salida son distintas, informar de cada recorrido por separado.

### Objetivos iniciales, sujetos a validación

| Métrica | Criterio propuesto en cada arquitectura |
| --- | --- |
| Apertura de JPEG de 24 MP | Mediana de primera imagen al menos un 15 % menor que Vista Previa. Percentil 95 y tiempo hasta nitidez iguales o mejores. |
| Memoria con esa foto | Huella estable al menos un 15 % inferior a Vista Previa. Tras 100 cambios y volver a la misma foto, comprobar que la memoria se estabiliza y las cachés respetan sus límites. |
| Navegación en colección preparada | Mediana al cambiar de archivo al menos un 10 % menor que Fotos. Sin imágenes obsoletas ni regresión del percentil 95. |
| Reposo | Por debajo del 0,5 % de un núcleo durante 60 s con una foto fija. Cero temporizadores periódicos propios para volver a dibujarla. |
| Vídeo 1080p a 30 fps | Intentar reducir un 10 % el tiempo de CPU por minuto frente a QuickTime sin más fotogramas perdidos, desfase de audio ni aumento de energía. Medir aparte 4K a 60 fps y HEVC. |
| Espacio | Hasta 15 MiB por `.app` nativa de distribución y 2 MiB de datos propios tras cerrar el ensayo de 1000 fotos sin favoritos. Menor crecimiento de datos propios que Fotos en el mismo ensayo. Cero duplicados de originales y cero exportaciones temporales abandonadas. |

Separar bytes descargados del DMG, tamaño lógico del paquete, bloques ocupados en APFS y crecimiento de preferencias, caché y temporales. Medir antes, durante y después, con `du -sk` como referencia de bloques y un inventario de tamaños de ficheros. Excluir las copias guardadas voluntariamente del cálculo de residuos. Las aplicaciones de Apple ya vienen instaladas y su coste adicional de instalación para el usuario es cero. La comparación útil de almacenamiento es cuánto **crece** el disco para la misma colección.

### Protocolo reproducible

1. Registrar modelo, RAM, CPU, GPU, sistema, versiones, arquitectura del proceso, energía, estado térmico, pantalla, frecuencia, escala, ventana y huella de los archivos. Usar Release sin depurador y medios locales idénticos. Cerrar otras cargas. Registrar si el códec se acelera por hardware y agrupar por perfil. Rosetta sirve para diagnosticar compatibilidad. Los resultados Intel requieren hardware Intel.
2. Separar primer uso tras reinicio, proceso cerrado con cachés calientes y proceso ya abierto. Para cada prueba repetible de latencia, hacer 30 pares como mínimo, alternando el orden A/B y B/A. Informar por separado de las pruebas tras reinicio con su tamaño de muestra real. Para energía, repetir al menos tres veces el mismo recorrido de cinco minutos.
3. Medir desde el mismo evento externo de apertura hasta detectar un patrón conocido en la imagen visible. Una segunda región de detalle fino indica nitidez final. Usar el mismo observador con [ScreenCaptureKit](https://developer.apple.com/documentation/screencapturekit/capturing-screen-content-in-macos), con permiso solo para el banco de pruebas. Registrar la resolución temporal. Repetir las mediciones de consumo sin grabar pantalla.
4. Muestrear la [huella de memoria física](https://developer.apple.com/videos/play/wwdc2022/10106/) en reposo y durante la operación con la misma herramienta. Separar pico, valor estable y servicios auxiliares identificables. Evitar sumar dos veces páginas compartidas. Registrar CPU por minuto y el [impacto energético relativo](https://support.apple.com/es-es/guide/activity-monitor/actmntr43697/mac). No convertir ese indicador a julios. Si una métrica de Apple resulta inaccesible, marcarla como no comparable.
5. Para localizar causas en OpenPhotos, marcar apertura, metadatos, decodificación, presentación, búsqueda y exportación con [OSSignposter](https://developer.apple.com/documentation/os/ossignposter). Usar Instruments con App Launch, Time Profiler, Hangs, Allocations, Leaks y VM Tracker según el problema. Repetir el mismo ensayo después de cada optimización.
6. Conservar datos brutos, fallos y resultados por archivo y arquitectura. Para métricas donde menos es mejor, calcular `ahorro (%) = 100 × (referencia − OpenPhotos) / referencia`. Si la referencia es cero, informar solo de la diferencia absoluta. Publicar mediana, percentil 95, número de pares e intervalo de confianza del 95 % de la diferencia emparejada. Si el intervalo incluye cero o la ventaja está dentro del error de captura, declarar el resultado inconcluyente. No extrapolar un resultado de JPEG a HEIC, vídeo u otros Mac.

## 7. Compilación y distribución para las dos arquitecturas

La [PR inicial de macOS](https://github.com/ej3mpl0/openPhotos/pull/1) usa `swiftc` y un puente C. Estas instrucciones se ejecutan desde la raíz de una revisión que incluya `tools/build-macos.sh`. Se necesitan las herramientas de Xcode y Rust con `rustup`. El script instala el destino de Rust correspondiente, compila la biblioteca estática y genera una aplicación con firma local de prueba.

```bash
set -euo pipefail
cargo test --locked -p openphotos-core
./tools/build-macos.sh arm64
./tools/build-macos.sh x86_64

for arch in arm64 x86_64; do
  app="dist/macos/$arch/OpenPhotos.app"
  plutil -lint "$app/Contents/Info.plist"
  test "$(xcrun lipo -archs "$app/Contents/MacOS/OpenPhotos")" = "$arch"
  codesign --verify --strict "$app"
done
```

Ejecutar las compilaciones de forma secuencial si comparten `macos/Generated/libopenphotos_ffi.a`. Para trabajar en paralelo usar la biblioteca de cada destino en `$CARGO_TARGET_DIR/<destino>/release/` y mantener los archivos intermedios separados. Conservar el mismo mínimo de sistema en [Rust](https://doc.rust-lang.org/rustc/platform-support/apple-darwin.html), Swift e `Info.plist`. Evitar `target-cpu=native` en las descargas públicas.

[Desktop checks](../../.github/workflows/desktop.yml) prueba la revisión combinada antes de fusionar. Cada Mac compila para su propia arquitectura, valida la aplicación y abre `assets/braies.jpg` hasta que el visor indica que ha dibujado la foto. El trabajo Intel también compila para Apple Silicon en la misma carpeta de trabajo, verifica que ningún fichero del paquete Intel haya cambiado y compara el identificador, las versiones y el sistema mínimo de ambos paquetes. En Windows se comprueban el espacio de trabajo de Cargo, el formato y el empaquetado. Para comprobar una PR anterior a la instalación del flujo, ejecutarlo desde `main` con el número de la PR en el campo `pr`. Revisar el commit indicado en el primer trabajo. Esta prueba de arranque deja pendientes la paridad visual, la apertura desde Finder y las mediciones de consumo de la sección 6.

Si se ofrece [Universal 2](https://developer.apple.com/documentation/apple-silicon/building-a-universal-macos-binary), combinar los dos ejecutables en un paquete de salida independiente antes de firmarlo y comprobarlo mediante `xcrun lipo -verify_arch arm64 x86_64` seguido de la ruta del ejecutable. Inspeccionar también las bibliotecas y los procesos auxiliares incluidos.

**Publicación directa.** Archivar de nuevo cada edición con firma Developer ID Application y Hardened Runtime. Mantener los símbolos de diagnóstico fuera de la descarga. Empaquetar cada aplicación en su DMG, firmarlo, [notarizarlo con Apple](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution) y adjuntar el comprobante al DMG con `stapler`. Verificar firma y Gatekeeper tras descargar en un Mac limpio de cada arquitectura. Generar sumas SHA-256 de los DMG finales y publicar notas, tamaño y requisito de sistema junto a cada descarga. Si se usa la Mac App Store, preparar su propio archivo firmado con App Sandbox y validar el envío en Xcode.

## 8. Orden de ejecución y criterios de entrega

- [ ] **Congelar Windows.** Ejecutar `cargo test --locked`. Generar PNG directos con [screenshots.ps1](../../tools/screenshots.ps1) usando `-Cover`, `-Compare`, `-Crop`, `-Video` y `-CheckLayouts`. Elegir material de prueba autorizado e incluir una foto consecutiva a la de comparación. Guardar entradas, escala, estado, versión y hashes. Los JPG promocionales de esta página solo sirven como referencia visual.
- [ ] **Prototipo en los dos Mac.** Extraer geometría, ventana y visor. Abrir la misma foto desde Finder. Comprobar escalas, permisos, zoom y redimensionado. Registrar tiempo visible, nitidez, memoria y tamaño de la primera compilación arm64 y x86_64.
- [ ] **Paridad visual.** Reproducir los 19 tamaños y escalas de [screenshots.rs](../../tools/screenshots.rs) en un renderizador de prueba. Incluir 550 × 385, 1260 × 840 y 1920 × 1080. Probar ambos lados de los umbrales de ancho y mover la ventana entre pantallas reales 1× y 2×. Comparar por control, con contenido, colores y tiempos fijos. Exigir cajas y acciones idénticas, colores planos idénticos en sRGB, tolerancia de un píxel físico en bordes suavizados y de un punto en la línea base de texto. Revisar cualquier solapamiento o corte nuevo.
- [ ] **Catálogo y fotos.** Probar una carpeta de 1000 archivos, JPEG de 2, 24 y 108 MP, PNG transparente, HEIC, TIFF, BMP, ICO, GIF y WebP animados. Registrar por sistema y arquitectura la compatibilidad de AVIF, RAW, SVG, HDR y archivos dañados. Verificar edición y exportación con los [casos de los editores](../../src/checks/editors.rs).
- [ ] **Vídeo.** Reutilizar [los clips sintéticos](../../tools/test-media.ps1). Añadir HEVC, frecuencia variable y 4K. Verificar orientación, sonido opcional, cortes, cancelación, cambio rápido de archivo y calidad de reproducción en los dos equipos. Documentar formatos sin soporte y ofrecer errores recuperables.
- [ ] **Publicación.** Ejecutar pruebas de actualización, permisos, firma, modo sin conexión, retirada de disco y exportación sin espacio. Repetir las mediciones de la sección 6 en los dos Mac. Entregar los dos DMG nativos, sus sumas y un informe por arquitectura junto con las diferencias conocidas. Mantener las pruebas de Windows en verde.

**Criterio de salida.** Exigir paridad funcional y visual en ambos Mac y revisar los resultados de consumo, rendimiento y espacio de cada uno. Si falla un objetivo, aislar el coste en Instruments, ensayar un cambio y repetir la prueba. Publicar únicamente las ventajas respaldadas por mediciones reproducibles para esa arquitectura y esa tarea.

<p align="center">
  <img src="docs/images/openphotos.png" alt="" width="92">
</p>

<h1 align="center">OpenPhotos</h1>

<p align="center">
  Visor de fotos y vídeos para Windows, escrito en Rust.<br>
  Abre un archivo, recorre la carpeta y compara dos tomas sin importar tu biblioteca.
</p>

<p align="center">
  <a href="https://github.com/ej3mpl0/openPhotos/releases/download/v1.0.0/OpenPhotos-Setup-1.0.0-x64.exe"><strong>Descargar instalador x64</strong></a>
  · <a href="https://github.com/ej3mpl0/openPhotos/releases/download/v1.0.0/OpenPhotos-1.0.0-windows-x64.zip">ZIP portátil</a>
  · <a href="docs/GUIA.md">Guía y atajos</a>
  · <a href="docs/benchmarks/README.md">Mediciones</a>
  · <a href="docs/README.en.md">English</a>
</p>

![OpenPhotos con una fotografía del lago de Braies y la tira de archivos de la carpeta](docs/images/01-visor.jpg)

## Pruébalo en un minuto

Abre una foto desde el Explorador o arrastra una carpeta a la ventana. Usa las flechas para recorrerla. Si encuentras dos tomas parecidas, pulsa **C**. La izquierda queda fija mientras cambias la derecha. Amplía sobre el detalle que te interesa y las dos vistas se moverán juntas.

| | |
| --- | --- |
| [![Galería de una carpeta de viaje](docs/images/02-galeria.jpg)](docs/images/02-galeria.jpg) | [![Comparación de dos fotografías del mismo valle](docs/images/03-comparar.jpg)](docs/images/03-comparar.jpg) |
| **Galería · G** Busca por nombre y filtra fotos, vídeos o favoritos. **A** marca una favorita y **Ctrl+L** las reúne aunque estén en distintas carpetas. | **Comparar · C** El zoom y el desplazamiento se sincronizan. **1** muestra el tamaño real y **F** vuelve a ajustar. |
| [![Recorte panorámico con cuadrícula](docs/images/04-recorte.jpg)](docs/images/04-recorte.jpg) | [![Reproductor de vídeo dentro del visor](docs/images/05-video.jpg)](docs/images/05-video.jpg) |
| **Recortar · X** Elige un encuadre libre, cuadrado, 4:3, 3:2 o 16:9. Pulsa **Intro** para guardar una copia. | **Vídeo · Espacio** Pausa sin salir de la carpeta. Copia el fotograma con **Ctrl+C** o guárdalo con **Ctrl+Mayús+S**. |

También puedes pegar capturas, ver los datos de cámara, reproducir GIF y WebP animados, girar una foto, iniciar una presentación con **F5** y recuperar el último archivo que enviaste a la papelera con **Ctrl+Z**. **F1** abre la ayuda.

## Rendimiento frente a Fotos de Microsoft

En este equipo, al abrir un **JPEG de 24 MP**, OpenPhotos mostró la primera imagen en **103 ms** y ocupó **41 MiB** de memoria residente. Fotos de Microsoft tardó **285 ms** y ocupó **185 MiB**. Son medianas de siete aperturas por visor.

![Tiempo de apertura y memoria residente de OpenPhotos y Fotos de Microsoft](docs/benchmarks/results.svg)

| Archivo | Rondas por visor | OpenPhotos, ms | Microsoft, ms | OpenPhotos, MiB | Microsoft, MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| JPEG · 1920 × 1080 | 7 | 89,18 | 313,88 | 40,24 | 176,66 |
| JPEG · 6000 × 4000 | 7 | 102,98 | 284,65 | 41,03 | 185,09 |
| JPEG · 12000 × 9000 | 7 | 167,30 | 282,14 | 43,88 | 197,77 |
| PNG · 3840 × 2160 | 3 | 196,51 | 283,41 | 42,25 | 195,68 |

**Qué se midió.** Windows 11 Pro 26300, Ryzen 7 7700X, 32 GiB de RAM y RTX 3060. OpenPhotos 1.0.0 x64 y Fotos de Microsoft 2608.1401.21.0. Un medidor externo detectó los primeros píxeles identificables en ventanas de 1260 × 840 y leyó el conjunto de trabajo del proceso dos segundos después. Se alternó el orden tras una apertura de calentamiento. Windows reutilizó el proceso precargado de Fotos. OpenPhotos arrancó en un proceso nuevo.

La primera imagen puede ser una previsualización. El resultado depende del archivo, el hardware y la caché. La serie se interrumpió durante el PNG y solo se incluyeron las rondas completas. En reposo con el JPEG de 24 MP, la mediana de CPU durante tres segundos fue 0,00 % frente a 1,04 % de un procesador lógico. La resolución del contador limita las lecturas pequeñas.

**Vídeo.** En una única prueba piloto con un MP4 H.264 a 720p, el primer fotograma apareció a los 444 ms en OpenPhotos y a los 611 ms en Fotos. Los dos procesos consumieron 46,875 ms de CPU durante unos 1,7 s. Con una sola ronda no se puede concluir qué reproductor es más eficiente.

[Metodología, límites y CPU](docs/benchmarks/README.md) · [Datos completos en JSON](docs/benchmarks/windows-11.json) · [Piloto](docs/benchmarks/pilot.json) · [Código de la prueba](tools/benchmark.ps1)

## Instalación

Para Windows x64, desde Windows 10 versión 2004. La versión 1.0.0 se ha probado en Windows 11. La interfaz está en español.

- **[Instalador por usuario](https://github.com/ej3mpl0/openPhotos/releases/download/v1.0.0/OpenPhotos-Setup-1.0.0-x64.exe)**. Instala en tu perfil. El acceso directo al escritorio y el registro en «Abrir con» son opcionales.
- **[Edición portátil](https://github.com/ej3mpl0/openPhotos/releases/download/v1.0.0/OpenPhotos-1.0.0-windows-x64.zip)**. Descomprime el ZIP y ejecuta `OpenPhotos.exe`. El visor ocupa 1,45 MiB. El paquete incluye la guía, los créditos y las licencias.

Los binarios de GitHub se distribuyen sin firma Authenticode. Windows puede mostrar un aviso de editor desconocido. Puedes comparar el resultado de `Get-FileHash .\OpenPhotos.exe -Algorithm SHA256` con las [sumas SHA-256 publicadas](https://github.com/ej3mpl0/openPhotos/releases/download/v1.0.0/SHA256SUMS.txt) o compilar desde el código fuente.

En **Preferencias → Aplicaciones predeterminadas** puedes elegir qué extensiones abre OpenPhotos. Windows conserva tus elecciones actuales hasta que las cambies.

### Formatos

- **Fotos**. JPEG, PNG, BMP, TIFF, GIF, WebP, ICO y SVG, entre otros. HEIC, AVIF y RAW dependen de los decodificadores instalados. Un SVG complejo puede usar características que Direct2D no interpreta.
- **Vídeos**. Media Foundation utiliza los códecs de Windows. Se ha probado la reproducción de MP4 con H.264 y AAC en horizontal y vertical, y de WMV. En MOV, MKV, WebM o HEVC la compatibilidad depende de las pistas y los componentes disponibles.
- **Exportación**. Guarda una copia JPEG o PNG de la foto, el recorte o el fotograma. Reemplazar el original después de un giro requiere confirmación y puede volver a comprimirlo. Conserva el original si necesitas sus metadatos.

## Cómo funciona

El visor usa Win32, Direct2D y DirectWrite. Para abrir fotos crea un dispositivo de software WARP sin esperar al controlador de la GPU dedicada. El primer vídeo activa Direct3D 11 y Media Foundation en la misma ventana.

- La foto solicitada tiene prioridad sobre los archivos vecinos. Al pasar rápidamente, las solicitudes antiguas dejan de ocupar la cola.
- Se decodifica una vista adaptada a la pantalla y se solicita más detalle al ampliar. Las cachés de fotos y miniaturas tienen presupuestos de 56 y 36 MiB. Las vistas activas y los recursos de vídeo pueden superar esos presupuestos.
- Cuando no hay cambios, el visor espera eventos. Al minimizar se pausa la reproducción.
- Los favoritos, ajustes y hasta ocho rutas recientes se guardan en el equipo. Puedes borrar el historial o desactivarlo. [Privacidad](PRIVACY.md).

## Compilar y contribuir

Instala Rust estable con el destino `x86_64-pc-windows-msvc`, Visual Studio Build Tools con las herramientas C++ y un SDK de Windows 10 u 11. La compilación publicada usó Rust 1.97.1.

```powershell
git clone https://github.com/ej3mpl0/openPhotos.git
cd openPhotos
cargo build --release --locked
.\target\release\openphotos.exe "C:\Fotos\Viaje"
```

| Tarea | Comando de PowerShell |
| --- | --- |
| Comprobar formato, Clippy, pruebas y crear el ZIP | `.\tools\build.ps1 -Test` |
| Añadir pruebas de vídeo y papelera con archivos temporales | `.\tools\build.ps1 -DesktopTests` |
| Crear el instalador con Inno Setup 6.7 o posterior | `.\tools\installer.ps1` |
| Volver a calcular las medianas publicadas | `.\tools\results.ps1` |
| Crear el MSIX con una identidad de Partner Center | [Guía de empaquetado](store/README.md) |

Ejecuta `build.ps1` antes de crear el instalador o el MSIX. Las pruebas de escritorio requieren una sesión de Windows y FFmpeg para generar muestras sintéticas. La aplicación distribuida usa los componentes de Windows y funciona sin FFmpeg, Node.js ni servicios en segundo plano.

Si encuentras un problema, [abre una incidencia](https://github.com/ej3mpl0/openPhotos/issues) con la versión de Windows, la extensión y los pasos para reproducirlo. Evita adjuntar imágenes personales o rutas privadas.

## Licencia y créditos

Código e icono bajo licencia [MIT](LICENSE). Las [fotografías del inicio](assets/CREDITOS.md) y las [imágenes de las capturas](store/CREDITOS.md) conservan sus licencias. Las distribuciones incluyen los avisos de las dependencias de Rust.

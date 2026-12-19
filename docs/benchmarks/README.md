# Cómo se midió el rendimiento

El objetivo era responder a dos preguntas cotidianas. ¿Cuánto tarda en aparecer la foto que acabas de abrir? ¿Cuánta memoria ocupa la ventana cuando dejas de interactuar con ella?

[Resultados de la serie](windows-11.json) · [Prueba piloto](pilot.json) · [Medidor](../../tools/ViewerBenchmark.cs) · [Generador de archivos](../../tools/benchmark.ps1) · [Cálculo de medianas](../../tools/results.ps1)

![Medianas de tiempo hasta ver la imagen y memoria residente](results.svg)

## Equipo y versiones

Prueba local del 19 de diciembre de 2026 con Windows 11 Pro, compilación 26300, Ryzen 7 7700X, 32 GiB de RAM y NVIDIA GeForce RTX 3060. Se comparó OpenPhotos 1.0.0 x64 en modo `release` con **Fotos de Microsoft 2608.1401.21.0** (`Microsoft.Windows.Photos`, producto [9WZDNCRFJBH4](https://apps.microsoft.com/detail/9wzdncrfjbh4)). Fotos de OneDrive es una aplicación distinta.

El ejecutable de OpenPhotos mide 1 522 176 bytes. El SHA-256 de la versión medida es `bf839e814855acb3dc4ba80eb5d0cd6c243d6c4921f33a54d86bedc4964827e6`. Una recompilación local puede generar otro hash.

## Resultados

Cada celda numérica, salvo el rango, es la mediana de las rondas completas de esa condición. Los dos visores recibieron exactamente los mismos archivos. La CPU se expresa como porcentaje de un procesador lógico.

| Archivo | Visor | n | Imagen visible, ms | Mín.–máx., ms | Residente, MiB | Privada, MiB | CPU, % |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| JPEG 1920 × 1080 | OpenPhotos | 7 | 89,18 | 82,08–106,88 | 40,24 | 14,60 | 0,00 |
| | Microsoft | 7 | 313,88 | 281,77–454,26 | 176,66 | 153,44 | 1,04 |
| JPEG 6000 × 4000 | OpenPhotos | 7 | 102,98 | 85,32–119,96 | 41,03 | 15,39 | 0,00 |
| | Microsoft | 7 | 284,65 | 268,53–300,89 | 185,09 | 198,16 | 1,04 |
| JPEG 12000 × 9000 | OpenPhotos | 7 | 167,30 | 163,47–184,13 | 43,88 | 16,11 | 0,00 |
| | Microsoft | 7 | 282,14 | 241,05–350,05 | 197,77 | 339,05 | 0,52 |
| PNG 3840 × 2160 | OpenPhotos | 3 | 196,51 | 195,95–227,74 | 42,25 | 14,88 | 0,00 |
| | Microsoft | 3 | 283,41 | 254,04–285,55 | 195,68 | 209,01 | 0,52 |

La serie se interrumpió durante el PNG. Se mantienen los tres pares completos y la lectura de Microsoft de la cuarta ronda en el archivo bruto. El cálculo excluye esa ronda porque falta su pareja. La serie principal no llegó al vídeo.

### Vídeo, una observación por visor

El [piloto](pilot.json) usó un MP4 H.264 de 1280 × 720, a 30 fps, sin audio. Tras el calentamiento hubo una sola ronda con 1 s de estabilización y 1,7 s de muestreo. Las marcas de color confirmaron que los dos reproductores avanzaban.

| Visor | Primer fotograma, ms | Residente, MiB | Privada, MiB | CPU, % | Ciclos del proceso |
| --- | ---: | ---: | ---: | ---: | ---: |
| OpenPhotos | 444,32 | 109,89 | 110,48 | 2,740 | 350 419 500 |
| Microsoft | 611,25 | 237,50 | 196,00 | 2,755 | 223 785 000 |

El tiempo de CPU registrado fue **46,875 ms en ambos procesos**. OpenPhotos acumuló más ciclos. Esta prueba corta sirve para comprobar la reproducción. Harían falta más muestras, resoluciones, códecs y pistas de audio para comparar la eficiencia de vídeo. Las lecturas JPEG del piloto quedan separadas de la serie principal.

## Procedimiento

1. FFmpeg genera cada archivo en su propia carpeta. Los JPEG y el PNG parten de la [foto de Luca Bravo](../../assets/CREDITOS.md), escalada y recortada con ruido de semilla fija. El MP4 contiene un patrón de prueba. Dos rectángulos de color en el centro permiten distinguir el contenido de una ventana vacía. El JSON recoge la versión de FFmpeg, el tamaño y el SHA-256 de cada archivo.
2. Una ronda de calentamiento por formato y visor queda registrada como `run = 0` y se excluye. Se alterna el orden de los visores en las sucesivas rondas. Se conserva la caché del sistema de archivos. Es una prueba de aperturas repetidas en la misma sesión de Windows.
3. El cronómetro de alta resolución comienza antes de solicitar la apertura. OpenPhotos arranca con `--new-window` y un perfil temporal vacío. Para Fotos se usa `ShellExecuteEx` con el controlador registrado para la extensión. Esto permite que Windows utilice el proceso que Fotos mantiene preparado. En todas las rondas de la tabla Microsoft reutilizó un proceso existente y OpenPhotos inició uno nuevo. El campo `Prelaunched` permite comprobarlo.
4. Se sitúa cada ventana a 1260 × 840 píxeles. Un proceso externo lee solo esa ventana con `PrintWindow` hasta detectar los dos colores de referencia. Se espera 6 ms entre intentos, sujetos a la planificación de Windows. `ImageMs` incluye la activación del visor y el coste de detectar esos píxeles. `WindowMs` es un dato auxiliar que indica cuándo se localizó la ventana.
5. Tras 2 s se registra el conjunto de trabajo del proceso de la ventana (`WorkingSet64`) y su memoria privada comprometida (`PrivateMemorySize64`). El primer dato incluye páginas compartidas residentes. El segundo puede incluir páginas fuera de la RAM. No se suman. El pico del JSON cubre la vida del proceso, que puede haber empezado antes de la prueba.
6. Se mide el incremento del tiempo de CPU durante 3 s y se divide por el tiempo real transcurrido. Un 0,00 % puede reflejar actividad por debajo de la resolución del contador. Se incluyen los ciclos del proceso para facilitar la inspección. En el MP4 una segunda comprobación detecta el cambio de cian a verde a partir del segundo 1,5.

## Cómo interpretar las cifras

- La primera imagen visible puede ser una previsualización. El test no espera a tener todos los píxeles originales en memoria. OpenPhotos solicita mayor detalle al ampliar.
- Las ventanas tienen las mismas dimensiones exteriores y cada app gestiona su espacio de imagen y sus controles. La activación desde un paquete de la Store y el inicio de un ejecutable portátil siguen rutas distintas.
- Se mide el proceso propietario de la ventana. No se incluyen otros procesos, servicios, la memoria de vídeo, el consumo eléctrico ni el coste del sistema de archivos.
- Una foto ampliada sintéticamente hasta 108 MP no representa todos los archivos de cámara. Una carpeta con miles de elementos, imágenes RAW o una sesión recién iniciada pueden arrojar resultados distintos. Las cifras se refieren a este equipo y a estas versiones.

## Recalcular sin abrir los visores

Desde la raíz del proyecto en PowerShell, con los JSON publicados, se pueden comprobar los números incluso sin tener instalado Fotos de Microsoft.

```powershell
.\tools\results.ps1 | Format-Table -AutoSize
.\tools\results.ps1 -Path docs\benchmarks\pilot.json -Cases video | Format-Table -AutoSize
```

El aviso de la cuarta ronda PNG es intencionado. Añade `-Exe .\dist\OpenPhotos.exe` para comprobar también el hash de la descarga.

## Hacer otra medición

> **Prueba interactiva.** Abre y cierra ventanas repetidamente. Puede interrumpir el trabajo y añadir archivos sintéticos al historial de Fotos de Microsoft. Usa un escritorio de pruebas con escala del 100 %, cierra Fotos y deja libre el equipo durante la ejecución.

Requiere PowerShell en Windows, FFmpeg con los filtros de prueba y `libx264`, y el visor de Microsoft instalado para la comparativa. El script consulta el controlador registrado, no instala programas ni cambia las asociaciones predeterminadas.

```powershell
.\tools\build.ps1 -Test
.\tools\benchmark.ps1 -Runs 7 -Cases jpeg2,jpeg24,jpeg108 -OutDir .local\medida-jpg
.\tools\benchmark.ps1 -Runs 3 -Cases png8 -OutDir .local\medida-png
.\tools\benchmark.ps1 -Runs 1 -Cases video -SettleMs 1000 -SampleMs 1700 -OutDir .local\piloto-video
.\tools\results.ps1 -Path .local\medida-jpg\measurements.json | Format-Table
```

Se puede añadir `-OpenPhotosOnly` para medir únicamente el ejecutable local y `-Capture` para conservar las capturas del calentamiento. Usa un directorio de salida nuevo en cada ejecución.

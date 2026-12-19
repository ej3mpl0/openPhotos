# OpenPhotos

Visor local de fotos y vídeos para Windows. Desde la versión 1.0.1, la interfaz está en inglés. Puedes instalarlo para tu usuario o ejecutar **OpenPhotos.exe** directamente. Si usas la edición portátil y vas a asociarla con tipos de archivo, guarda el ejecutable en una carpeta estable.

## Para empezar

- Arrastra un archivo o una carpeta a la ventana. También puedes pulsar **Ctrl+O** para abrir un archivo, **Ctrl+Mayús+O** para abrir una carpeta o **Ctrl+V** para pegar una captura.
- Usa **←** y **→** para recorrer la carpeta. Pulsa **G** para ver la galería. Puedes buscar por nombre, cambiar el orden y filtrar fotos, vídeos o favoritos.
- Con la rueda amplías el punto bajo el cursor. Arrastra para desplazar la imagen. Si prefieres pasar de foto con la rueda, actívalo en **Settings**. **Ctrl+rueda** seguirá haciendo zoom.
- Haz clic en el icono de OpenPhotos para volver al inicio. **F1** abre la ayuda y **Esc** sale del modo activo o cierra la ventana.

## Atajos

| Acción | Teclas |
| --- | --- |
| Ir al primer o último archivo | Inicio, Fin |
| Buscar en la carpeta | Ctrl+F |
| Ajustar el tamaño de las miniaturas en la galería | Ctrl+rueda, +, − |
| Mostrar u ocultar la tira de miniaturas | T |
| Marcar o desmarcar favorito | A |
| Abrir los favoritos de todas las carpetas | Ctrl+L |
| Ver datos del archivo y de la cámara | I |
| Ajustar la imagen a la ventana | F o 0 |
| Ver al 100 % | 1 |
| Alternar entre ajuste y tamaño real | Clic central |
| Acercar o alejar | +, − |
| Pantalla completa | Doble clic o F11 |
| Cambiar el fondo oscuro, blanco o de cuadros | B |
| Comparar dos fotos | C |
| Girar a la derecha o a la izquierda | R, Mayús+R |
| Recortar | X |
| Copiar una imagen, recorte o fotograma | Ctrl+C |
| Guardar una copia PNG o JPEG | Ctrl+Mayús+S |
| Guardar un giro sobre el original, previa confirmación | Ctrl+S |
| Copiar la ruta | Ctrl+Mayús+C |
| Mostrar en el Explorador | E |
| Cambiar nombre sin cambiar la extensión | F2 |
| Enviar a la papelera, previa confirmación | Supr |
| Restaurar el último archivo enviado a la papelera en esta sesión | Ctrl+Z |
| Usar como fondo de escritorio, previa confirmación | D |
| Iniciar o detener la presentación | F5 |
| Cambiar el intervalo durante la presentación | +, − |
| Cerrar la ventana | Ctrl+W |

### Comparar

Pulsa **C**. La foto izquierda queda fija y las flechas cambian la derecha. El zoom y el desplazamiento están vinculados. **C** o **Esc** vuelve a la vista individual.

### Recortar y guardar

Pulsa **X**. Mueve la selección arrastrando el interior y cambia su tamaño desde los bordes. Arrastra fuera de la selección para dibujar otra. Las teclas **1 a 5** eligen recorte libre, cuadrado, 4:3, 3:2 o 16:9. **R** intercambia ancho y alto en los formatos rectangulares. **0** selecciona la imagen completa. **Intro** guarda una copia y **Esc** cancela.

Para conservar el archivo y sus metadatos originales, usa **Save a copy**. Las copias contienen la imagen visible con el giro y recorte aplicados. El zoom no recorta la imagen. **Ctrl+S** permite sustituir un JPEG, PNG, BMP o TIFF de una sola página tras girarlo. Se vuelve a codificar la imagen, lo que puede afectar a la calidad de un JPEG. Para vídeos y animaciones se exporta una imagen fija.

### Vídeos

| Acción | Teclas |
| --- | --- |
| Pausar o continuar | Espacio o clic sobre el vídeo |
| Avanzar o retroceder 5 segundos | Ctrl+→, Ctrl+← |
| Variar el volumen | Ctrl+↑, Ctrl+↓ |
| Silenciar o activar el sonido | M |
| Cambiar velocidad | V |
| Repetir el vídeo | L |

También puedes arrastrar la barra de tiempo, ampliar un fotograma y copiarlo o guardarlo. En una presentación, el vídeo termina antes de pasar al siguiente archivo. Al minimizar, OpenPhotos pausa el vídeo y las animaciones. Al restaurar, continúa si se estaban reproduciendo.

## Preferencias y privacidad

OpenPhotos guarda ajustes, rutas de favoritos y, si está activado el historial, hasta ocho rutas recientes en `%LOCALAPPDATA%\OpenPhotos\openphotos.ini`. Puedes borrar o desactivar el historial desde el inicio. Estas acciones conservan tus archivos y favoritos. La galería usa las miniaturas de Windows y mantiene una caché temporal en memoria.

Desde la versión 1.0.2, el visor cifra las rutas para tu cuenta de Windows la próxima vez que guarda la configuración. Las versiones anteriores pueden sobrescribir estas listas porque no saben leerlas. Si Windows no puede descifrarlas, OpenPhotos conserva el archivo sin modificarlo. Para recuperarlas, usa la cuenta y el equipo originales.

En **Settings → Default apps** puedes abrir la configuración de Windows y elegir las extensiones. Con el instalador o la edición portátil, este botón registra OpenPhotos para tu usuario. La edición MSIX utiliza la declaración de formatos del paquete. En todos los casos tú eliges el visor predeterminado.

Para retirar la edición portátil, ejecuta `OpenPhotos.exe --unregister` antes de borrar el programa si habías activado el registro. Si usaste el instalador o la Store, desinstala desde Configuración de Windows. El instalador conserva tus ajustes y favoritos. Para eliminarlos, cierra OpenPhotos y borra el archivo de preferencias. Consulta la [política de privacidad](https://github.com/ej3mpl0/openPhotos/blob/main/PRIVACY.md).

La reproducción utiliza Media Foundation. Los formatos disponibles dependen del contenido del archivo y de los códecs de Windows. Algunas imágenes HEIC, AVIF o RAW y vídeos HEVC, MKV o WebM pueden requerir extensiones adicionales. Si un archivo no se abre, prueba **More options → Open with…**.

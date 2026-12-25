# Privacidad de OpenPhotos

**Versión 1.1.0 · 25 de diciembre de 2026 · Editor Ejemplo**

OpenPhotos es un visor local para Windows. Puedes usarlo sin cuenta y sin conexión. La aplicación no incorpora publicidad, analítica, telemetría ni un servicio de almacenamiento. El editor no recibe tus fotos, vídeos, metadatos ni el historial de uso.

## Archivos y portapapeles

Al abrir un archivo, OpenPhotos lee la carpeta que lo contiene para que puedas recorrerla. Puede leer archivos cercanos, miniaturas y metadatos para preparar la navegación y la información de la foto. Los metadatos pueden incluir el autor y las coordenadas GPS guardadas en el archivo. OpenPhotos no solicita la ubicación del dispositivo. No crea una biblioteca en la nube. Las operaciones de guardar, renombrar, enviar a la papelera o cambiar el fondo de escritorio requieren una acción del usuario.

Al pegar, el visor lee la imagen o el archivo que hayas copiado. Al copiar, puede enviar una imagen, un fotograma o una ruta al portapapeles del sistema. La sincronización del portapapeles y el historial de Windows dependen de la configuración de tu equipo.

## Qué se conserva

El editor de fotos y el recorte de vídeo procesan los archivos en tu equipo. Al guardar una copia, OpenPhotos escribe un archivo temporal en la carpeta de destino y le da el nombre elegido al terminar la exportación. Si el vídeo original tiene sonido, el recorte lo incluye cuando dejas marcada la opción **Keep audio**. Fuera del editor, la aplicación pide confirmación antes de reemplazar una foto girada.

OpenPhotos guarda las preferencias, la posición de la ventana, las rutas marcadas como favoritas y hasta ocho rutas recientes si el historial está activo. El historial está activado de forma predeterminada. Puedes ver los recientes en la pantalla de inicio y los favoritos con **Ctrl+L**.

Las rutas pueden incluir nombres personales. Desde la versión 1.0.2, OpenPhotos las cifra con la protección de datos de Windows (DPAPI) para tu cuenta. Otras aplicaciones que se ejecuten con tu misma cuenta podrían leerlas. El volumen, la posición de la ventana y los demás ajustes se guardan en texto plano. Las versiones 1.0.0 y 1.0.1 guardaban también las rutas en texto plano. La nueva versión las cifra la próxima vez que guarda correctamente la configuración.

- En la versión portátil y el instalador, la ruta predeterminada es `%LOCALAPPDATA%\OpenPhotos\openphotos.ini`. Si has definido `OPENPHOTOS_HOME` se usa ese directorio.
- En la versión MSIX, Windows puede redirigir los archivos locales al espacio privado del paquete. Desde Configuración de Windows puedes restablecer los datos de la aplicación.
- Puedes desactivar o vaciar los recientes desde el inicio. Para retirar un favorito, abre la foto y pulsa **A**. Para eliminar toda la configuración de la versión portátil o instalada, cierra el visor y elimina `openphotos.ini`. Tus fotos y vídeos se conservan.
- El visor mantiene una caché temporal en memoria. Windows puede conservar sus propias miniaturas, elementos recientes y registros del sistema. Si eliges habilitar el diagnóstico local con `OPENPHOTOS_TRACE`, el registro queda en la ruta que indiques y puede incluir información sobre los archivos abiertos.

## Integración con Windows

El registro opcional de formatos se aplica al usuario actual. En la edición MSIX lo administra Windows. La elección de la aplicación predeterminada se realiza en Configuración de Windows.

Si abres archivos de una carpeta sincronizada, una unidad de red u otra aplicación mediante **Open with**, Windows y los proveedores correspondientes pueden acceder a la red. Cada proveedor gestiona sus propios datos. El botón **Settings → Privacy policy** abre esta política en GitHub en tu navegador. GitHub gestiona esa visita según su propia política de privacidad.

## Contacto

Puedes contactar con el equipo de OpenPhotos mediante [las incidencias del proyecto](https://github.com/ej3mpl0/openPhotos/issues). Este espacio es público. Omite las fotos privadas, las rutas personales y cualquier dato sensible de los informes.

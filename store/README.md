# Distribución de OpenPhotos

![Ilustración para la cabecera de la ficha de OpenPhotos](../docs/images/portada.jpg)

La aplicación para Windows se publica como MSIX x64. La versión descargable desde GitHub ofrece también un instalador por usuario y un ZIP portátil. El procedimiento siguiente permite reproducir las entregas con una cuenta de desarrollador propia.

## Preparar el paquete

1. Compila el proyecto con el SDK de Windows 10 u 11 instalado.

   ```powershell
   .\tools\build.ps1 -Test
   ```

2. En Partner Center, abre el producto reservado y copia los valores de **Identidad del producto** en `.local\store-identity.json`. El directorio `.local` queda fuera del repositorio. Usa las mayúsculas y el nombre de la reserva exactos. El campo `sid` es opcional.

   ```json
   {
     "name": "Package/Identity/Name",
     "publisher": "CN=valor de Package/Identity/Publisher",
     "publisherDisplayName": "Package/Properties/PublisherDisplayName",
     "displayName": "Nombre reservado del producto",
     "familyName": "Package Family Name",
     "sid": "Package SID"
   }
   ```

3. Ejecuta el empaquetador. También puedes proporcionar otro JSON mediante `-Identity`.

   ```powershell
   .\tools\store.ps1
   ```

   Windows calcula la familia y, si se indicó, comprueba el SID. El script obtiene la versión del ejecutable, deja en cero la cuarta parte, añade las asociaciones de [catalog.rs](../src/catalog.rs) y crea `dist\store\OpenPhotos-1.0.0.0-x64.msix` con [MakeAppx](https://learn.microsoft.com/en-us/windows/msix/package/create-app-package-with-makeappx-tool). A continuación extrae su contenido y verifica el hash de cada archivo. La validación local y la certificación de la Store son pasos independientes.

4. Para la vía MSIX, carga el archivo `.msix` en el producto reservado. [Microsoft lo firma durante la distribución](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options). El MSIX que genera este proyecto carece de firma para instalación local. Usa el instalador EXE o el ZIP para probar la aplicación directamente.

El manifiesto declara `runFullTrust` para ejecutar el proceso Win32 con los permisos del usuario. La edición empaquetada delega la gestión de las asociaciones en Windows. El texto propuesto para justificar esta capacidad está en [la ficha en español](listing.es-ES.json), junto con descripción, palabras clave, pies de foto y notas para certificación. Es una fuente editable de textos, no un archivo oficial de importación.

## Instalador y ZIP para GitHub

Con Inno Setup 6.7 o posterior y el idioma español instalados, ejecuta `.\tools\installer.ps1` después de `build.ps1`. La compilación genera el instalador y actualiza `dist\SHA256SUMS.txt`. El instalador solo escribe en el perfil del usuario. El registro de formatos y el acceso directo al escritorio son opcionales.

## Capturas y composición

El renderizador de prueba crea imágenes de la interfaz real en un búfer gráfico. Usa una carpeta de demostración con varias fotografías y un vídeo compatible. La foto que sigue a `-Compare` en orden natural se utiliza como segunda toma. No uses material privado.

```powershell
.\tools\screenshots.ps1 -Cover "C:\Viajes\Lago.jpg" -Compare "C:\Viajes\Valle.jpg" -Crop "C:\Viajes\Barca.jpg" -Video "C:\Viajes\Costa.mp4" -OutDir .local\capturas
npm ci --prefix store/art --ignore-scripts
node store/art/render.mjs .local/capturas dist/store/Galeria
```

El último comando acepta como tercer argumento opcional un directorio para las imágenes del README. Node.js y las fuentes de esta herramienta solo se utilizan para la maquetación. Los fondos están en [art/backgrounds](art/backgrounds).

- `01-Estudio` presenta las seis funciones sobre un escenario de fotografía, con titulares en español y ventanas completas.
- `02-Nocturna` ofrece una variante oscura con titulares y encuadres más cerrados.
- `03-Sin-titulares` muestra la misma interfaz sobre el escenario de estudio, sin textos publicitarios. Estas tres series son PNG de 2560 × 1440.
- `04-Capturas` conserva las seis vistas originales de 1920 × 1080.
- La portada es una ilustración sin texto en PNG de 1920 × 1080. El icono de la aplicación mide 300 × 300.

[Microsoft recomienda evitar mensajes promocionales añadidos a las capturas](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/screenshots-and-images). La tercera y cuarta series cumplen esa recomendación. Las fotografías de las capturas tienen sus [propios créditos](CREDITOS.md).

Consulta los campos vigentes de [la ficha del producto](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/add-and-edit-store-listing-info), [la información adicional](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/add-additional-information) y [los requisitos del paquete](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/app-package-requirements). Completa el cuestionario de edad, mercados, precio y opciones de publicación con la información de tu cuenta.

# Infernum Launcher

[![RELEASE](https://img.shields.io/github/v/release/Infernum-Studio/Infernum-Launcher?style=for-the-badge)](https://github.com/Infernum-Studio/Infernum-Launcher/releases/latest)
[![BUILD](https://img.shields.io/github/actions/workflow/status/Infernum-Studio/Infernum-Launcher/ci.yml?branch=main&style=for-the-badge&logo=github)](https://github.com/Infernum-Studio/Infernum-Launcher/actions/workflows/ci.yml)
[![LICENSE](https://img.shields.io/github/license/Infernum-Studio/Infernum-Launcher?style=for-the-badge&logo=opensourceinitiative&logoColor=white&label=Licencia)](LICENSE)
[![DISCORD](https://img.shields.io/discord/1399396880844062742?style=for-the-badge&logo=discord&logoColor=white&label=Discord&color=5865F2)](https://discord.gg/RZuNWDvDQg)

Launcher oficial de Minecraft para los eventos de Infernum Studio. En él inicias sesión (no-premium soportado), eliges un evento disponible y le das a jugar.

![Launcher](.github/captura.webp)

## Descargar

Descárgalo desde la [última versión](https://github.com/Infernum-Studio/Infernum-Launcher/releases/latest):

| OS | Archivo | Actualización automática |
|---|---|---|
| Windows | `x64-setup.exe` | Sí |
| Linux (cualquier distro) | `.AppImage` | Sí |
| Debian, Ubuntu | `.deb` | No |
| Fedora, openSUSE | `.rpm` | No |
| Arch Linux | `.pkg.tar.zst` | No |

Con los que no se actualizan solos, el launcher te avisa al abrirlo y te da el enlace de descarga. Es obligatorio instalar la nueva versión para poder usar el launcher.

En **Windows** puede salir un aviso de SmartScreen porque el instalador no está firmado. No es ningún virus, Windows simplemente avisa si tu aplicación no tiene un certificado (que cuesta dinero). Pulsa **Más información** y luego **Ejecutar de todas formas**.

El **AppImage** necesita permisos de ejecución en Linux para abrirlo por primera vez:

```sh
chmod +x infernum-launcher_x86_64.AppImage
```

## Cómo se juega

1. Añade tu cuenta de Microsoft o un nombre no-premium.
2. Elige cuánta RAM quieres darle a Minecraft. Normalmente nuestros eventos no necesitan más de 3GB.
3. Cuando lancemos un evento al público, si eres un participante confirmado podrás entrar seleccionándolo y pulsando **JUGAR**.

Para saber cuándo haremos un evento, cómo participar o ver los spoilers y novedades, entra a nuestro [Discord](https://discord.gg/RZuNWDvDQg).

## Se encarga de todo

- Actualiza todos los mods cuando es necesario la próxima vez que abras Minecraft.
- Se sincroniza para mostrarte todos los eventos nuevos.
- Muestra las noticias de los eventos y te avisa si hay una importante.
- Te avisa cuando hay una actualización disponible, o si puede se auto-actualiza al abrirlo.

## FAQ

**¿Es un launcher como cualquier otro?**
- No. Este launcher está hecho única y exclusivamente para jugar los eventos de Infernum Studio, y solo se usa cuando algún evento sea lanzado para que los usuarios lo jueguen, para los beta testers o durante el desarrollo de los eventos.

**El juego crashea, ¿qué hago?**
- Pulsa el botón **Abrir registros** que sale al crashear y abre un ticket de soporte técnico en nuestro [Discord](https://discord.gg/RZuNWDvDQg). Intentaremos solucionarlo lo antes posible.

**¿Puedo añadir otros mods al modpack?**
- No. El launcher moverá todos los mods que no sean del modpack del evento a otra carpeta. Esto es para que todos jueguen en las mismas condiciones.

**¿Es seguro iniciar sesión con mi cuenta premium?**
- Sí. Nuestro launcher es de código abierto, por lo que cualquiera puede revisarlo y ver qué hacemos. Además, todo el sistema de autenticación está gestionado por nuestro fork [theseus](https://github.com/Infernum-Studio/theseus).

**¿El launcher envía algún dato personal?**
- No. El launcher solo envia reportes a nuestro sistema si el juego crashea o si algún mod añadido por el usuario fue eliminado. Esos datos se anonimizan antes de ser enviados, por lo que no vemos ningún dato personal tuyo. Puede desactivarse en ajustes.

## Compilar (solo para devs)

Necesitas [Rust](https://rustup.rs), Node 22 o superior, [pnpm](https://pnpm.io) y JDK 17 o superior. En Linux también hace falta [WebKitGTK](https://webkitgtk.org/).

Abrir el launcher en modo desarrollador:

```sh
pnpm install
pnpm tauri dev
```

¿Has encontrado un error? Abre un [issue](https://github.com/Infernum-Studio/Infernum-Launcher/issues) y cuéntanos qué estabas haciendo, tu sistema y la versión del launcher, que sale abajo del todo en Ajustes.

## Créditos y licencia

Este launcher está hecho con [Tauri](https://tauri.app) y [Vue](https://vuejs.org). El sistema que instala y abre Minecraft es [theseus](https://github.com/Infernum-Studio/theseus), nuestro fork del launcher de [Modrinth](https://github.com/modrinth/code).

El código se publica bajo la licencia [GPL-3.0](LICENSE).

No es un producto oficial de Minecraft. No está aprobado por Mojang Studios ni Microsoft ni asociado con ellos.

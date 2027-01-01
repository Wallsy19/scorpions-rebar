# Scorpion's Rebar: Resizable BAR para tarjetas NVIDIA, AMD e Intel Arc

[English](../README.md) · [简体中文](README.zh-CN.md) · **Español** · [Português (Brasil)](README.pt-BR.md) · [Русский](README.ru.md) · [Türkçe](README.tr.md) · [Français](README.fr.md) · [日本語](README.ja.md) · [Magyar](README.hu.md)

> Esta es una versión corta. La [página en inglés](../README.md) lo tiene todo y siempre es la más actual. Desde la versión 1.8.0, el instalador y el programa Games siguen el idioma de Windows; con la lista de arriba a la derecha puedes elegir otro. La pantalla de la propia memoria USB está en inglés.

**¿Hablas español? ¡Ayúdanos!** Ningún hablante nativo ha revisado todavía esta página, así que no podemos asegurar que todo esté bien. Si quieres, [ayúdanos a corregirla](https://github.com/Wallsy19/scorpions-rebar/issues/new?template=translation.yml): basta con enviar la frase que está mal y cómo la dirías tú. No hace falta saber programar.

Una memoria USB da Resizable BAR a tarjetas **NVIDIA** y **AMD** cuando la BIOS no puede, **sin flashear nada**: sin BIOS modificada y sin cambios en la tarjeta. Un pequeño programa en la memoria USB abre la ventana grande y después inicia Windows o Linux.

- **Para todos los juegos y programas**, hasta que reinicies. Cada vez que enciendas el PC, inícialo desde la memoria USB.
- **Fácil de deshacer.** Reinicia sin la memoria USB y la ventana grande desaparece. Solo se conservan los ajustes del controlador gráfico que hayas cambiado, hasta que los deshagas.
- **Con Secure Boot (arranque seguro) desactivado o activado.**
- **Gratis.**

**[Descargar la última versión](https://github.com/Wallsy19/scorpions-rebar/releases/latest)**

> [!NOTE]
> No se flashea nada, así que ningún flasheo fallido puede dejar inservible tu placa base. Lo uso en mi propio PC, y hasta ahora nadie ha informado de daños. Si un arranque sale mal, mantén pulsado el botón de encendido, saca la memoria USB y enciende el PC como siempre. Si la pantalla sigue en negro, sin siquiera la imagen de la BIOS, desenchufa el cable de alimentación durante 30 segundos. Guarda antes tu trabajo y, si usas BitLocker, ten a mano tu clave de recuperación. Lee [Antes de empezar](#antes-de-empezar).

## ¿Funciona con mi tarjeta?

| Estado | Tarjeta |
|---|---|
| ✅ Funciona (probado por nosotros o por usuarios) | GTX 1650, GTX 1660 Super, GTX 1660 Ti, RTX 2060 6 GB, RTX 2060 12 GB, RTX 2060 Super, RTX 2070, RTX 2070 Super, RTX 2080 Super, RTX 2080 Ti, RTX 3060 12 GB, RTX 5060 Ti 16 GB, GTX 1050 Ti, GTX 1060 6 GB, GTX 1070, GTX 1080, GTX 1080 Ti, Titan Xp, AMD RX 6750 GRE 12 GB, AMD RX 7600, AMD RX 6600, AMD RX 6600M, AMD RX 5500 XT, AMD RX 580, AMD RX 560 4 GB, AMD RX 470, AMD RX Vega 56 |
| 🟡 Aún sin probar: cuéntanos cómo te fue | Las demás RTX 20 y GTX 16; en placas cuya BIOS no tiene la opción Resizable BAR, las RTX 30, 40 y 50 y las AMD RX 400 a RX 9000, RX Vega y Radeon VII; las demás GTX 10 y la Titan V, solo a partir de la versión 1.9.3 |
| ❌ No es posible | GTX 900 y anteriores; AMD R9, R7 y anteriores; gráficos integrados en el procesador; placas sin UEFI |

¿Tu tarjeta aún no se ha probado? La primera vez, pulsa **R**: solo crea un informe y no cambia nada. Por favor, [envíanoslo](https://github.com/Wallsy19/scorpions-rebar/issues/new/choose).

¿Tienes una RTX 30 o más nueva, o una AMD, y tu BIOS tiene la opción Resizable BAR? Usa esa opción: no necesitas la memoria USB.

## Antes de empezar

- En la configuración de la BIOS, **activa Above 4G Decoding**. ¿No existe ese ajuste? En un PC de sobremesa ya no siempre hace falta: con Windows, la versión 1.9.3 puede funcionar sin él.
- El PC debe poder arrancar por UEFI. Si Windows se instaló a la antigua (en `msinfo32`, el modo de BIOS no es *UEFI*), también funciona en la mayoría de las placas: el instalador añade los archivos de arranque que faltan.
- **BitLocker o cifrado de dispositivo:** ten a mano tu **clave de recuperación**, porque Windows puede pedírtela.
- ⚠️ **Si eliges una memoria USB en el instalador, se borra todo lo que contiene.**

## Cómo se usa

1. Descarga `Scorpions-Rebar-<version>-Setup.exe` desde [Releases](https://github.com/Wallsy19/scorpions-rebar/releases/latest) y ábrelo (Windows 10 y 11). El instalador no tiene un certificado de pago, así que Windows puede mostrar un aviso como *Windows protegió su PC*: haz clic en *Más información* y luego en *Ejecutar de todas formas*.
2. Elige tu memoria USB y haz clic en **Crear**. El instalador elige la versión adecuada según tengas Secure Boot activado o no, y te dice qué hacer después. Con una RX 400, RX 500, RX Vega o Radeon VII también pregunta si debe activar el ajuste que necesita el controlador de AMD: haz clic en *Sí*.
3. Reinicia, abre el menú de arranque (F12 en Gigabyte, F8 en ASUS, F11 en MSI y ASRock) y elige la línea `UEFI:` de la memoria USB.
4. Pulsa una tecla:

   | Tecla | Qué hace |
   |---|---|
   | **Enter** (o espera 10 segundos) | Inicia el sistema con la ventana grande |
   | **N** | Inicia el sistema como siempre |
   | **R** | Solo crea un informe; no cambia nada |

5. La pantalla puede quedarse negra uno o dos minutos. Si no aparece nada después de 5 minutos, mantén pulsado el botón de encendido, saca la memoria USB y enciende el PC como siempre.
6. En Windows, abre `Scorpions-Rebar-Games.exe` en la memoria USB. Con una tarjeta NVIDIA, haz clic en **Activar para todos mis juegos**: si no, el controlador de NVIDIA no usa la ventana grande en la mayoría de los juegos. Con una tarjeta AMD, te muestra si el controlador de AMD la usa.

**¿Está activado?** En *GPU-Z*, abre *Advanced* y elige *Resizable BAR*: mira el tamaño de la ventana. Sin el programa son 256 MB. Lo que cuenta es el tamaño: en las GTX 16 y RTX 20, la aplicación de NVIDIA siempre dice que no, y es normal.

## Con Secure Boot activado

Solo la primera vez tienes que aprobar la clave de este proyecto. Las pantallas azules están en inglés:

1. *Security Violation*: pulsa Enter.
2. *Press any key to perform MOK management*: pulsa una tecla antes de 10 segundos.
3. Elige **Enroll key from disk**, luego la memoria USB y luego `scorpions-rebar.cer`.
4. Elige **View key 0** para comprobar la clave. Debajo de *[Fingerprint]* debe poner:

   ```
   d6 a7 e5 2c 84 6c a2 80 67 7f
   ed 4c 03 9e 1a f9 ba b5 de 8d
   ```

   Si no coincide, no sigas: elige **Continue** y luego **No**. Si coincide: pulsa Enter, elige **Continue** y luego **Yes**.
5. Elige **Reboot** y arranca otra vez desde la memoria USB.

## Qué puedes esperar

No esperes milagros: algunos juegos van más rápido, otros igual y otros más lentos. **Buscar el mejor**, en el programa Games, mide un juego con distintos ajustes y te dice cuál es el mejor.

El programa de la memoria USB no lee ni modifica los archivos ni la memoria de ningún juego, y no instala controladores.

## Si no funciona

Reinicia sin la memoria USB. Después [envíanos un informe](https://github.com/Wallsy19/scorpions-rebar/issues/new/choose) con el archivo `scorpions-rebar.txt` de la memoria USB. Puedes escribir en español. ¡Cuéntanoslo también si funcionó!

Más detalles en la página en inglés: [tarjetas AMD](../README.md#amd-cards), [Secure Boot](../README.md#with-secure-boot-on), [problemas y soluciones](../README.md#if-it-does-not-work).

## Licencia

Es código abierto bajo la [GNU GPL, versión 3](../LICENSE.md): puedes usarlo gratis, compartirlo, modificarlo y publicar tu propia versión, siempre con la misma licencia y con el código fuente. El [crédito](../CREDIT.md) debe conservarse en cada copia y en cada versión modificada, y una versión modificada debe indicar que lo es. Lo que vale son los textos en inglés. El crédito es esta línea:

```
Scorpion's Rebar by Wallsy: https://github.com/Wallsy19/scorpions-rebar
```

Las únicas descargas oficiales están en la página de [Releases](https://github.com/Wallsy19/scorpions-rebar/releases) de este proyecto. NVIDIA y AMD no han creado, respaldado ni aprobado este proyecto.

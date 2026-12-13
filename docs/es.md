# Dictado en vivo para Omarchy

[Documentación principal](../README.md) · [Pruebas](validation.md) · [Modelos](models.md)

Dicta en español, inglés, italiano o portugués desde cualquier aplicación con entrada de texto. El reconocimiento se ejecuta en tu equipo. El modo **Auto** detecta el idioma y permite cambiarlo entre frases. Una pausa breve ayuda cuando cambias de idioma.

## Instalación

Desde la raíz del repositorio, en una sesión de Omarchy con Rust estable, Cargo y las [dependencias de escritorio](../README.md#install), ejecuta

```sh
scripts/models
scripts/desktop install
```

Puedes comprobar el panel durante cuatro segundos sin encender el micrófono.

```sh
omarchy-shell alexr1712.live-dictation preview
```

## Uso

Para revisar antes de pegar, coloca el cursor en un editor, pulsa **Super + Espacio** y abre **Dictado en vivo**. El cuadrado detiene la grabación y la × descarta el texto.

Para activar los atajos de Omarchy, ejecuta `scripts/desktop select`. Esto cambia el servicio de dictado predeterminado y recuerda el anterior.

- **Alt + Espacio** inicia el dictado. Vuelve a pulsarlo para terminar y pegar.
- **Alt derecho** graba mientras lo mantienes pulsado y pega al soltar.
- Si cambias de ventana, podrás revisar y copiar el resultado. Comprueba el campo de destino si cambias de pestaña.

No hay un límite de tiempo fijo. El panel muestra la parte más reciente del dictado y al copiar o pegar obtienes el texto completo. El silencio mantiene la grabación activa. **Detén o cancela antes de bloquear el equipo**. Los resultados pendientes de revisión caducan a los cinco minutos. El historial del portapapeles puede guardar lo que copies.

## Actualización y desinstalación

Después de actualizar el repositorio, repite los dos comandos de instalación. Si cambió la interfaz, la barra de Omarchy puede desaparecer unos segundos.

Abre **Desinstalar Dictado en vivo** desde **Super + Espacio** o ejecuta `live-dictation-uninstall`. El menú permite conservar los modelos y preferencias o borrarlos. Si el servicio sigue seleccionado, se restaura la selección anterior. También puedes usar `scripts/desktop remove` para conservar tus datos o `scripts/desktop remove --purge` para borrar los modelos predeterminados y las preferencias. Ambos comandos actúan sin confirmación.

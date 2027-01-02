# Guía de uso

[English](guide.md)

## Tu primera transmisión

1. En **Producción**, haz clic en **Agregar input** y elige la cámara.
2. En **Mezclador**, haz clic en **Agregar audio** y elige el micrófono o la consola.
3. Crea una escena por cada momento del culto con el botón **+** de Escenas: Alabanza, Predicación, Anuncios.
4. En el engrane de arriba, entra a **Transmisión**, elige YouTube o Facebook y pega tu clave.
5. Elige una escena. Aparece en **Vista previa**. Con el botón blanco (o la barra espaciadora) pasa a **En vivo**.
6. Haz clic en **Transmitir**.

Lo que está al aire siempre lleva borde rojo.

Para transmitir a YouTube y a Facebook al mismo tiempo, activa **Transmitir a dos lugares a la vez** en Ajustes, Transmisión. Tu internet tiene que subir el doble. Si uno de los dos se corta, el otro sigue.

## Acomodar la imagen

- Arrastra un input en Vista previa para moverlo. Tira de una esquina o usa la rueda del mouse para cambiar su tamaño.
- El engrane de cada input abre cuatro secciones: **Colocar**, **Opciones** (resolución de la cámara, archivo del video), **Filtros** (pantalla verde, color, recorte) y **Audio**.
- Un mismo input puede estar en varias escenas: **Agregar input**, **Ya abiertos**.

## Overlays

Los ocho círculos muestran algo encima de cualquier escena, por ejemplo el logo. El primer clic pide qué mostrar; después, cada clic lo muestra o lo quita. Con el botón derecho cambias su lugar, tamaño y entrada. Los overlays 6, 7 y 8 los usa el programa para la Biblia, los subtítulos y los títulos.

## Títulos

Escribe el nombre y el cargo en la pestaña **Títulos** y haz clic en **Mostrar título**. El engrane cambia el diseño.

Para usar un diseño de tu iglesia, por ejemplo hecho en Canva, elige **Tu imagen**. Si la imagen tiene la forma de la pantalla (16:9) la cubre entera; si es una placa, se acomoda al tamaño del nombre. **Hacia el centro** y **Hacia arriba** mueven el título.

## Biblia

En la pantalla **Biblia**, usa **Cargar Biblia** con uno de estos archivos:

- el ZIP `Spanish-json.zip` de BibleAquifer;
- un JSON;
- un TXT con un versículo por renglón: `Juan 3:16 Porque de tal manera...`

Un clic elige, Mayús + clic elige varios, doble clic muestra en vivo. También puedes escribir `Juan 3:16-18` en el buscador.

El engrane junto a los diseños cambia la letra, el tamaño y los colores.

## Voz

En la pestaña **Voz**, descarga el reconocimiento una sola vez (39 MB). Después haz clic en **Escuchar**. Cuando alguien cita un versículo aparece una tarjeta con **Mostrar** y **Descartar**: nada sale al aire sin que lo confirmes, salvo que lo cambies en Ajustes, Voz.

Ahí mismo se encienden los subtítulos en vivo. El audio nunca sale de tu computadora.

## Momentos

Mientras grabas o transmites:

- **Guardar los últimos 30 s** crea un clip de lo que acaba de pasar, en la carpeta `clips` junto a tus grabaciones.
- **Marcar** anota un momento con nombre, por ejemplo "Testimonio".
- Los cambios de escena, los versículos y los títulos se anotan solos.

Al terminar, **Copiar capítulos para YouTube** los deja listos para la descripción del video. La grabación también los lleva dentro y los deja en un archivo `.capitulos.txt`.

## Celular

En Ajustes, **Celular**, haz clic en **Encender** y escanea el código. El celular y la computadora tienen que estar en la misma red WiFi.

El PIN viaja sin cifrar por esa red. Sirve para que nadie entre por accidente; no abras ese puerto a internet.

## Audio por la red y consola X Air

- **Agregar audio**, **Audio por WiFi** recibe el sonido de otra computadora o de la consola con WiFi Audio Sender o VBAN.
- En la pantalla **Audio**, **Consola X Air** se conecta a una XR12, XR16 o XR18 por su IP.
- Cada canal va a las mezclas M, A y B. En **Master y mezclas** eliges cuál se graba y cuál se transmite.

## Proyector y Multiview

En Ajustes, **Pantallas**, abre la **Salida limpia** en el monitor del proyector: muestra solo lo que está al aire. El **Multiview** muestra todas las escenas; un clic lleva una a Vista previa y dos clics la pasan al aire. Con Esc se cierran.

## Atajos

| Tecla | Qué hace |
|---|---|
| Espacio | Transición |
| Enter | Corte |
| Ctrl + R | Grabar o detener |
| Ctrl + G | Guardar clip |
| Ctrl + K | Marcar momento |
| Ctrl + L | Título |
| Ctrl + B | Biblia |
| Ctrl + U | Subtítulos |
| Ctrl + M | Multiview |
| F1, F2, F3 | Biblia, Producción, Audio |
| Ctrl + 1 a 8 | Overlays |
| 1 a 9 | Elegir un input de la escena |

Se cambian en Ajustes, **Atajos**.

## Si algo falla

- **La cámara está negra o dice "sin señal".** Cierra otros programas que la usen y haz clic en **Volver a conectar**, en el engrane de la cámara.
- **Transmitir se corta.** Baja la calidad en Ajustes, Imagen y calidad. Arriba se ven los cuadros perdidos.
- **Va lento.** Prueba **Tarjeta gráfica** en la misma sección.
- **Otra cosa.** En Ajustes, Acerca de, **Abrir el registro de errores** te lleva al archivo `registro.txt`. Adjúntalo al reportar el problema y revisa antes que no lleve datos privados.

# Labor Grimoire

[English](README.md)

Una app de escritorio gratuita para quienes buscan trabajo. Cuentas la verdad sobre tu trabajo una sola vez, y la app te ayuda a preparar una buena postulación para cada vacante.

![Una postulación con sus requisitos a la izquierda y el CV a la derecha](docs/images/application.png)

## Qué hace

- **Lee tu CV** desde un PDF, un DOCX, un texto o tu archivo de LinkedIn, y te pide confirmar cada dato.
- **Lee una vacante** que pegas, y muestra qué pide, cuáles de tus datos responden y señales de fraude.
- **Hace un CV y una carta para cada vacante**, en PDF y DOCX, solo con datos que confirmaste. Cada línea muestra de dónde viene.
- **Reúne las preguntas pendientes de todas tus postulaciones** en una lista, para que respondas cada una una sola vez.
- **Llena el formulario en tu navegador**, y te deja la última revisión y el botón.
- **Recuerda qué enviaste** y cuándo volver a preguntar.

Funciona en español y en inglés, y cada documento puede estar en cualquiera de los dos idiomas.

## Qué no hace nunca

- No inventa ni mejora un dato, y no te pone una calificación.
- No envía una postulación, no acepta una declaración y no crea una cuenta.
- No responde preguntas sobre tu edad, género, raza, salud, religión o familia.
- No tiene cuenta, anuncios ni telemetría. Tus datos se quedan en tu computadora. Los detalles están en [Privacy](docs/privacy.md), en inglés.

Puedes usar una IA para algunas palabras, con un texto copiado o con tu propia clave. Está apagada al inicio, nada la necesita, y la app marca las palabras que tus datos no respaldan.

## Instalar

Todavía no hay una descarga, así que el paquete se hace desde el código. Funciona en Linux y Windows. Necesitas la versión de Node que dice `.node-version`, [pnpm](https://pnpm.io), [Rust](https://rustup.rs) y las [bibliotecas de sistema de Tauri](https://v2.tauri.app/start/prerequisites/).

```sh
git clone https://github.com/opengrimoire/labor-grimoire.git
cd labor-grimoire
pnpm install
pnpm run package
```

El paquete queda en `target/release/bundle`: un `.deb` para Debian y Ubuntu, o un instalador para Windows. En Debian y Ubuntu:

```sh
sudo apt install ./target/release/bundle/deb/*.deb
```

Para llenar formularios, abre los ajustes de la app y sigue los pasos de la extensión del navegador. Funciona con Chrome, Chromium, Brave y Edge.

## Conoce sus límites

- La app lee archivos y vacantes con reglas, y las reglas se equivocan. Ves y corriges todo antes de que cuente.
- Puede no notar una señal de fraude. Que no haya una advertencia no significa que la vacante sea segura.
- El llenado de formularios está probado con Greenhouse, Lever, Ashby y Workable. En otros formularios puede dejarte más campos.
- Un navegador instalado con Snap o Flatpak probablemente no puede conectarse con la app.

## Participar

[CONTRIBUTING.md](CONTRIBUTING.md), en inglés, dice cómo empezar. La licencia es [AGPL 3.0](LICENSE), y [credits](docs/credits.md) nombra el trabajo de otras personas en la app.

# Guía

[English](en.md) · [Français](fr.md) · **Español** · [TUIverse](../../README.es.md)

Todo lo que hace TUIverse. ¿Acabas de llegar? Lee las dos primeras partes, el resto puede esperar.

- [Instalar](#instalar)
- [La interfaz](#la-interfaz)
- [Tareas habituales](#tareas-habituales)
- [Lo que promete](#lo-que-promete)
- [Un catálogo vivo](#un-catálogo-vivo)
- [Comandos](#comandos)
- [Gestores de paquetes](#gestores-de-paquetes)
- [Perfiles de ejecución](#perfiles-de-ejecución)
- [Cambiar de máquina](#cambiar-de-máquina)
- [Apariencia y teclas](#apariencia-y-teclas)
- [Archivos](#archivos)
- [Si algo va mal](#si-algo-va-mal)
- [Límites](#límites)
- [Licencia](#licencia)

## Instalar

Descarga el archivo de tu sistema desde la [última versión](https://github.com/Pierre747/tuiverse/releases/latest), abre un terminal en su carpeta y ejecuta el comando. En ARM64, cambia `x86_64` por `aarch64`; no hay paquete de Arch ya preparado para ARM, usa la AppImage.

| Sistema | Comando |
|---|---|
| Arch, CachyOS, Manjaro, EndeavourOS | `sudo pacman -U ./tuiverse-x86_64.pkg.tar.zst` |
| Debian, Ubuntu, Mint, Pop!_OS | `sudo apt install ./tuiverse-x86_64.deb` |
| Fedora, AlmaLinux, Rocky | `sudo dnf install ./tuiverse-x86_64.rpm` |
| openSUSE | `sudo zypper install --allow-unsigned-rpm ./tuiverse-x86_64.rpm` |

Los paquetes añaden TUIverse al menú de tu escritorio. No están firmados, y algunos gestores lo avisan. Para actualizarlo, mira [Actualizar TUIverse](#actualizar-tuiverse).

### AppImage

Un solo archivo que funciona en cualquier Linux, sin instalar nada. Permite su ejecución, en las propiedades del archivo o con este comando, y luego haz doble clic en él:

```bash
chmod +x tuiverse-x86_64.AppImage
```

TUIverse se abre en una ventana de terminal y propone añadirse al menú de tus aplicaciones. Entonces se copia en `~/.local/bin`: puedes borrar el archivo descargado. `tuiverse menu --remove` lo deshace.

Usa FUSE, presente en la mayoría de los sistemas. Si indica que no puede montarse, esta opción la descomprime mientras dura la ejecución:

```bash
./tuiverse-x86_64.AppImage --appimage-extract-and-run
```

### Archivo comprimido

`tuiverse-…-x86_64-linux.tar.gz` contiene solo el programa. Es estático: descomprímelo y pon `tuiverse` donde quieras. Ya tiene permiso para ejecutarse: descomprímelo y haz doble clic en `tuiverse`, como con la AppImage.

### Comprobar una descarga

Descarga `SHA256SUMS` de la misma versión y ejecuta:

```bash
sha256sum --check --ignore-missing SHA256SUMS
```

### Compilarlo tú mismo

Con Rust 1.88 o posterior:

```bash
git clone https://github.com/Pierre747/tuiverse
```

```bash
cargo install --path tuiverse/crates/tuiverse --locked
```

La primera vez que se abre en un escritorio, TUIverse propone añadirse al menú de aplicaciones, con su icono. `tuiverse menu` hace lo mismo en cualquier momento.

### Actualizar TUIverse

En la pestaña `Updates`, `v` busca también una versión más reciente de TUIverse. Aparece entonces la primera de la lista: Intro muestra lo que va a pasar, `y` lo acepta. TUIverse descarga el archivo de GitHub, comprueba su suma publicada y vuelve a abrirse. Una AppImage o un archivo comprimido se sustituye en su sitio, sin contraseña. Un paquete lo instala tu gestor de paquetes. En un terminal: `tuiverse upgrade tuiverse`.

¿Compilado con Cargo, o instalado con el paquete de otra persona? Actualízalo igual que lo instalaste.

**Dos copias.** Una AppImage probada primero y luego un paquete: la copia antigua puede abrirse en lugar de la nueva. Desde la versión 1.1.4, TUIverse lo avisa al abrirse, muestra dónde están las dos, y `y` borra la antigua. Tus favoritos, notas y ajustes se quedan. Solo borra su propio archivo, en tu carpeta personal, y si ningún gestor de paquetes lo instaló. Si no, te dice qué desinstalar. Para ver las copias tú mismo: `type -a tuiverse`.

### Desinstalar TUIverse

| Instalado con | Comando |
|---|---|
| Arch | `sudo pacman -R tuiverse-bin` |
| Debian, Ubuntu | `sudo apt remove tuiverse` |
| Fedora | `sudo dnf remove tuiverse` |
| openSUSE | `sudo zypper remove tuiverse` |
| AppImage | borra el archivo |

Tus ajustes se quedan en los directorios indicados en [Archivos](#archivos).

## La interfaz

El programa está en inglés. `tuiverse` abre la interfaz, que tiene tres pestañas:

- **Installed**: tus aplicaciones de terminal, marcadas `● Installed` en verde.
- **Catalog**: las aplicaciones que puedes instalar.
- **Updates**: las que tienen una versión más reciente.

Escribe `/`, unas letras y luego Intro para abrir una aplicación. La búsqueda abarca lo instalado, después el catálogo, y ofrece preguntar en línea a tus gestores de paquetes. Al salir de una aplicación, vuelves a la lista.

Lo que puedes hacer con la aplicación elegida siempre aparece en botones: abrir, actualizar, desinstalar, instalar. Funcionan con el teclado y con el ratón. En la mayoría de los terminales, mantén pulsada Mayús para seleccionar texto.

| Tecla | Acción |
|---|---|
| Intro | Abrir, o instalar lo que aún no está |
| `/` | Buscar |
| `d`, Supr | Desinstalar |
| `i` | Instalar |
| `u` | Actualizar esta aplicación. Si viene de los repositorios de Arch: todo el sistema, como exige Arch |
| `U` | Actualizar todo |
| `v` | Comprobar las actualizaciones |
| flechas, `j` `k`, `g` `G` | Moverse |
| ← →, Tab, `1` `2` `3` | Cambiar de pestaña |
| `l` `h` | Leer la ficha, volver a la lista |
| `o` | Elegir lo que muestra la primera pestaña: favoritas, abiertas hace poco, ocultas, todos los programas |
| `s` | Cambiar el orden |
| `a` | Abrir con argumentos, en otro directorio u otra copia |
| `f` `x` `c` | Favorita, ocultar, corregir el tipo. `c` y luego `TUI` añade un programa a tus aplicaciones |
| `n` `t` | Escribir una nota, elegir colecciones. `/#nombre` encuentra una colección |
| `p` | Preguntar al propio proyecto su última versión |
| `D` | Panel de resumen |
| `r` | Volver a buscar las aplicaciones instaladas |
| `?` `q` | Ayuda, salir |

## Tareas habituales

**Ver lo que está instalado.** Abre TUIverse: es la primera pestaña.

**Instalar una aplicación.** Pestaña `Catalog`, o `/` y unas palabras. Intro muestra el comando; `y` lo acepta.

**Instalar algo que no está en el catálogo.** `/`, escribe su nombre y elige «Not here? Press Enter to search your package managers online».

**Desinstalar.** Elige la aplicación y pulsa `d` o el botón rojo. `Tab` en la ventana quita también las dependencias que ya nadie necesita. Tus archivos personales se quedan.

**Actualizar.** Pestaña `Updates`, `v` para comprobar, y luego `u` para una aplicación o `U` para todo.

**Ocultar lo que no te interesa.** `x`. Para recuperarlo: `o`, luego Hidden, y otra vez `x`.

## Lo que promete

- **Ningún programa se ejecuta para saber qué es.** Los archivos solo se leen. Solo se ejecuta lo que tú abres, directamente y sin shell.
- **Cada veredicto se explica**: `tuiverse info <app>` muestra las pruebas y `tuiverse classify` lo corrige.
- **Lo desconocido sigue siendo desconocido.** Una versión o un repositorio que falta nunca se inventa.
- **Nada de red sin pedirlo.** Buscar en los repositorios, comprobar las actualizaciones e instalar pasan por tus gestores de paquetes. El AUR, crates.io, npm, el proxy de Go y PyPI reciben entonces las palabras buscadas, o los nombres de lo que has instalado desde ellos. `disabled_managers` permite excluir algunos. Comprobar las actualizaciones lee también la última versión de TUIverse en GitHub. `p` pregunta al repositorio git del proyecto elegido. El catálogo solo se descarga si lo aceptaste: una vez al día, desde GitHub, el mismo archivo para todos. Contiene descripciones y nombres de paquetes, nunca una orden. Para cambiar de opinión, pulsa `r` en el catálogo, o escribe `catalog_updates = true` o `false` en `config.toml`. `tuiverse catalog --refresh` lo descarga al momento. Nada más sale de tu máquina.
- **Nada cambia sin confirmación.** Cada operación muestra primero el comando exacto y los paquetes afectados. Después, el gestor hace sus propias preguntas en tu terminal, donde `sudo` pide la contraseña. TUIverse nunca la ve.
- **Nunca una actualización parcial en Arch.** Si hay actualizaciones pendientes, instalar un paquete actualiza todo el sistema, y se avisa.

## Un catálogo vivo

Cada semana:

- **Buscamos nuevas aplicaciones de terminal**: en GitHub, en listas públicas como [awesome-ratatui](https://github.com/ratatui/awesome-ratatui) y [Terminal Trove](https://terminaltrove.com/), y entre las [propuestas por sus desarrolladores](https://github.com/Pierre747/tuiverse/issues/new?template=application.yml).
- **Comprobamos cada una antes de añadirla**: una interfaz real a pantalla completa, código libre, una versión publicada y un paquete que pueda instalar un gestor conocido por TUIverse. Nada se añade por suposición ni sin la aprobación del proyecto.
- **Revisamos las que ya están**: ¿sigue activo el proyecto, existen aún sus paquetes? Los proyectos abandonados dejan de proponerse. Si tienes uno, sigue instalado y TUIverse lo reconoce.

Todo esto ocurre por nuestra parte. TUIverse no rastrea la web desde tu máquina: descarga el resultado una vez al día, si lo aceptaste.

## Comandos

Cada comando funciona sin la interfaz, en un script o por costumbre. `tuiverse <comando> --help` explica uno.

| Comando | Función |
|---|---|
| `launch <app> [argumentos]` | Abrir sin pasar por la interfaz. `--profile <nombre>` usa un perfil |
| `export`, `import <archivo>` | Recuperar tus aplicaciones en otra máquina |
| `note <app> [texto]` | Mostrar o escribir una nota |
| `tag`, `untag <app> <colección>` | Poner en una colección, que muestra `list --collection` |
| `catalog [palabras]` | Aplicaciones del catálogo, instaladas o no |
| `search <palabras>` | Buscar en todo lo que ofrecen tus gestores |
| `updates` | Comprobar las actualizaciones. `--all` incluye todos los paquetes |
| `install <paquete>` | Instalar. `repositorio/nombre` elige el repositorio, `aur/nombre` el AUR, `cargo:nombre` otro gestor |
| `upgrade [aplicación]` | Actualizar todo el sistema, o una aplicación. `--no-aur` deja el AUR aparte, `--manager flatpak` actualiza lo que viene de Flatpak. `tuiverse` actualiza el propio TUIverse |
| `remove <aplicación>` | Desinstalar. `--unneeded` quita también las dependencias que ya nadie necesita |
| `log` | Operaciones hechas con TUIverse |
| `upstream <aplicación>` | Última versión publicada por el proyecto, leída en sus etiquetas git |
| `draft <comando>`, `check-entry <archivo>` | Para [contribuir al catálogo](../../crates/core/catalog/README.md) (en inglés) |
| `scan` | Resumen. `--full` ignora los análisis en caché |
| `list` | Aplicaciones verificadas. `--all` incluye todos los programas |
| `info <app>` | Pruebas, paquetes, copias, enlaces |
| `doctor` | Gestores, directorios, problemas |
| `menu` | Añadir TUIverse al menú de aplicaciones, con su icono, si ningún paquete lo hizo. `--remove` lo quita |
| `classify <app> <tipo>` | Corregir un veredicto |
| `favorite`, `unfavorite`, `hide`, `unhide`, `add <ruta>` | Ajustar la lista |

`scan`, `list`, `info`, `search`, `updates` y `doctor` aceptan `--json`.

`install`, `upgrade`, `remove` e `import` aceptan `--dry-run`, que muestra el plan sin hacer nada.

## Gestores de paquetes

El del sistema responde primero. Para otro, escribe su nombre: `tuiverse install npm:gtop`.

| Gestor | Lee y desinstala | Busca | Actualiza uno | Actualiza todo |
|---|---|---|---|---|
| `pacman`, con Paru o Yay | sí | sí | solo AUR | sí |
| `apt` | sí | sí | sí | sí |
| `dnf` 4 y 5 | sí | sí | sí | sí |
| `flatpak` | sí | sí | sí | sí |
| `brew`, solo fórmulas | sí | sí | sí | sí |
| `cargo` | sí | sí | sí | no |
| `npm`, paquetes globales | sí | sí | sí | no |
| `pipx`, `uv` | sí | no: PyPI no lo ofrece | sí | sí |
| `go` | sí | no: Go no lo ofrece | sí | no |

- **Cualquiera puede publicar** en crates.io, PyPI, npm o como módulo de Go, y la instalación puede ejecutar código del autor. TUIverse lo recuerda cada vez. Las aplicaciones del catálogo llevan la marca `TUI`: los nombres de sus paquetes se han comprobado.
- Lo que otro programa necesita se queda: si una desinstalación arrastrara otras, TUIverse la rechaza.
- npm nunca instala en un directorio del sistema. Homebrew nunca se ejecuta como root.
- Go no sabe desinstalar: TUIverse muestra y ejecuta `rm` sobre el propio programa.
- Con `pipx` y `uv`, la aplicación de terminal es a veces una parte opcional de su paquete. TUIverse la pide: `qbit-ops[tui]`. Instalada sin ella, la aplicación no se abre: desinstálala e instálala de nuevo desde TUIverse.
- Una versión que has fijado, un paquete retenido, o un programa venido de un repositorio git o de un directorio, se deja como está.

## Perfiles de ejecución

Algunas aplicaciones solo se abren con una palabra más, como `qbit-ops tui`. Para las del catálogo, TUIverse la añade.

`a` abre un formulario: programa, argumentos, directorio y variables (`NOMBRE=valor`, separadas por espacios). Dale un nombre y Ctrl-S lo guarda. Después se elige en la primera línea, o con `launch --profile`.

Un perfil puede contener un secreto. Se guarda sin cifrar en `library.toml`, que solo tú puedes leer, y su contenido no aparece ni en los registros ni en las exportaciones.

## Cambiar de máquina

```bash
tuiverse export > applications.toml
```

`--collection <nombre>` o `--favorites` limita la lista, `--notes` añade tus notas. En la otra máquina:

```bash
tuiverse import applications.toml
```

Lo que falta se instala tras confirmarlo, con otro gestor si el catálogo conoce uno allí. Tus favoritas y colecciones se suman a las que ya existen.

## Apariencia y teclas

En `~/.config/tuiverse/config.toml`:

```toml
colors = "light"      # dark, light, contrast, terminal, none
icons = "unicode"     # none, unicode, nerd (requiere una fuente Nerd Fonts)
animations = false    # por defecto: sí, salvo por SSH
mouse = false         # por defecto: sí

[theme]               # opcional: nombre, número de 0 a 255 o #rrggbb
accent = "#ff79c6"

[keys]                # opcional: una tecla por comando
remove = "X"
```

- Colores: `text`, `background`, `accent`, `dim`, `good`, `warn`, `danger`, `selected-text`, `selected-background`.
- Las animaciones se detienen tras un minuto sin pulsar nada, y cuando la ventana pierde el foco.
- Los colores exactos requieren un terminal que los anuncie (`COLORTERM=truecolor`). Los demás reciben el más cercano de 256, sin las luces detrás del título.
- Comandos: `quit`, `help`, `search`, `down`, `up`, `first`, `last`, `details`, `list`, `view`, `sort`, `scan`, `check`, `install`, `upgrade`, `upgrade-all`, `upstream`, `remove`, `favorite`, `hide`, `classify`, `launch-with`, `note`, `collections`, `dashboard`.

## Archivos

| Ubicación | Contenido |
|---|---|
| `~/.config/tuiverse/config.toml` | `extra_paths = ["/opt/tools"]`, [apariencia y teclas](#apariencia-y-teclas), `standard_paths = false` para limitarse al `PATH`, `aur_helper = "yay"` (o `"paru"`, `"none"`), `disabled_managers = ["npm"]`, `catalog_updates = false` |
| `~/.local/share/tuiverse/library.toml` | Tus favoritas, correcciones, notas, colecciones y perfiles. El único archivo que merece una copia de seguridad |
| `~/.local/state/tuiverse/history.jsonl` | Aplicaciones abiertas y cuándo, sin argumentos |
| `~/.local/state/tuiverse/operations.jsonl` | Registro de instalaciones, actualizaciones y desinstalaciones |
| `~/.cache/tuiverse/` | Se puede borrar en cualquier momento |

## Si algo va mal

**Falta una aplicación.** `tuiverse doctor` muestra los directorios recorridos y los problemas encontrados. Añade un programa con `tuiverse add <ruta>`, o un directorio con `extra_paths`. TUIverse solo muestra las aplicaciones de terminal de las que está seguro: las de su catálogo y las que tú confirmas. Las demás están en el menú `o`, en «Every program»: allí, `c` y luego `TUI` añade una a tus aplicaciones.

**En la lista hay algo que no es una aplicación de terminal.** `x` lo oculta, `c` corrige su tipo.

**Los colores se ven pobres.** Tu terminal solo anuncia 256 colores. Si admite más, ábrelo con `COLORTERM=truecolor`.

**No hay animaciones.** Están desactivadas por SSH y se detienen tras un minuto sin pulsar nada. `animations = true` las activa también por SSH.

**No se puede seleccionar texto.** Mantén pulsada Mayús, o pon `mouse = false`.

**Parece que faltan actualizaciones en Arch.** Instala `pacman-contrib`.

**¿Otra cosa?** [Cuéntanoslo](https://github.com/Pierre747/tuiverse/issues), con lo que muestra `tuiverse doctor`. Léelo antes: contiene nombres de directorios.

## Límites

- Las operaciones salen de la interfaz mientras se ejecutan. Es a propósito: en un panel integrado, tu contraseña pasaría por TUIverse.
- Sin logotipos gráficos, solo un símbolo por categoría.
- La última versión de un proyecto requiere `git`. Queda «unknown» si sus etiquetas no siguen una numeración clara, o si el catálogo no conoce su repositorio.
- Las dependencias de un paquete del AUR no aparecen en la vista previa: las muestra Paru o Yay.
- Un paquete en conflicto con otro, como `gvim` con `vim`, se rechaza en la vista previa. Instálalo con `pacman`, que ofrece el reemplazo.
- Comprobar los repositorios requiere `pacman-contrib` (`checkupdates`). Sin él, TUIverse avisa de que pueden faltar actualizaciones.
- El AUR requiere Paru o Yay, instalado en `/usr/bin`. **Ninguno de los dos se ha probado aún de verdad**: el formato de sus respuestas viene de su código fuente.
- Un paquete `-git` queda «unknown» si el AUR no anuncia nada más reciente.
- DNF solo simula como root: la vista previa muestra lo que has pedido, y el propio DNF muestra el resto antes de preguntar.
- Con `dnf` y `flatpak`, los paquetes retenidos por sus propios ajustes no se señalan.
- `--unneeded` solo sirve con `pacman`, `apt` y `dnf`.
- Homebrew debe pertenecerte a ti o a root. Los casks no se gestionan.
- Cargo conserva las características elegidas («features»), no otras opciones como `--git`.
- Zypper, apk, XBPS, Portage, Nix y Snap no se gestionan. Allí se encuentran los programas, pero sin versión ni origen.
- La detección no es exhaustiva. El análisis estático dice que un programa *puede* ocupar toda la pantalla, lo que también es cierto de algunos comandos. El [estudio](../01-etude.md) (en francés) da cifras.

## Licencia

Código: MIT o Apache-2.0, a tu elección. Catálogo: CC0.

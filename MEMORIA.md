# MEMORIA.md — estado de `mcp-memoria` en jorgito

> Generado desde el MCP remoto (`jorgito`). Muestra qué sabe el agente de este proyecto
> y cómo está organizada esa memoria. Si falta algo, se agrega con las tools y se refleja acá.

## Contexto global del usuario (aplica a TODOS los proyectos)

Guardado en `global_ctx` con tools `global_guardar` / `global_listar`. Se incluye automáticamente al inicio de cada `memoria_para_tarea`.

- **preferencia / Idioma y trato:** español rioplatense informal, usar "vos", respuestas claras y accionables.
- **preferencia / No repetir explicaciones:** consultar jorgito antes de preguntar.
- **flujo / Automatización por defecto:** configurar MCP y hooks una vez; consultar y guardar sin que el usuario lo pida.
- **flujo / Auto-deploy por push:** no pedir redeploy manual; verificar después del push.
- **estrategia / Sistemas multi-parte:** padre + hijos; servicios externos son proyectos propios.
- **estrategia / Conocimiento curado vs historial:** dedupe para decisiones/lecciones/errores; cambios append-only.
- **anti-patron / VOLUME en Dockerfile:** crea volúmenes anónimos en Dokploy; usar Volume Mount con nombre.
- **anti-patron / Bearer para git push:** git necesita Basic usuario:token.
- **herramienta / Stack del MCP:** Rust + rmcp + SQLite/FTS5 + axum, servidor global `jorgito`.
- **preferencia / Secretos fuera de la memoria:** tokens en Environment/header, nunca en jorgito.

## Identidad

| Campo | Valor |
|---|---|
| Nombre en memoria | `mcp-memoria` |
| Stack | Rust + rmcp + SQLite + FTS5 (+ axum en modo HTTP) |
| Repo | https://github.com/jorgrodri/jorgito-mcp |
| Rama / commit local | `main` · ver `git log` más abajo |
| URL prod | `-` |
| URL dev/docs | `-` (docs del repo: `API.md`) |

## Cómo está guardada la memoria

- **proyectos** / **cambios**: identidad e historial. Los cambios son append-only y se deduplican por día.
- **decisiones** / **lecciones** / **errores**: conocimiento curado. Se actualizan por clave natural
  (`proyecto+titulo`, `sintoma+stack`), no se duplican.
- **endpoints / skills_usadas**: contratos de API y efectividad de skills.
- **memoria_fts**: índice FTS5 con sinónimos y búsqueda semántica opcional (embeddings).
- **proyecto_padre / tipo**: permiten sistemas multi-parte (padre + frontend/backend/desktop).

## Ficha actual desde el VPS

# mcp-memoria
ruta: D:\mcp-memoria | stack: Rust + rmcp + SQLite + FTS5 | estado: activo | desde: 2026-12-07 01:25:07
resumen: MCP de memoria persistente por proyecto: decisiones, errores/fixes, endpoints y ranking de skills
repo: https://github.com/jorgrodri/jorgito-mcp
url prod: - | dev: - | docs: -
 padre: - | tipo: -

## Proyectos relacionados
sin subproyectos

## Endpoints / API
- GET /health = healthcheck | Chequeo publico para Dokploy | auth: ninguna
- POST /mcp = MCP JSON-RPC | Streamable HTTP del MCP, JSON-RPC sobre SSE | auth: Bearer MCP_TOKEN

## Decisiones (como se hizo)
- Rust + SQLite con rmcp oficial: Server MCP en Rust con rmcp 3.x, SQLite embebido y transporte stdio (motivo: binario unico sin runtime, arranque instantaneo y facil de mover a un VPS) (descartado: TypeScript + SDK oficial (mas ejemplos, requiere Node))
- Dedupe por clave natural: Lecciones y decisiones hacen upsert por (proyecto,titulo); errores por (sintoma,stack) sumando ocurrencias (motivo: evitar ruido cuando el agente vuelve a guardar lo mismo) (descartado: insertar todo y deduplicar al leer)
- Nombre del servidor MCP: jorgito: La clave en opencode.json pasa de memoria a jorgito; el namespace de tools es jorgito.* (motivo: pedido del usuario: quería un nombre propio para invocarlo) (descartado: memoria, memoria-proyectos)
- Repo GitHub publico jorgito-mcp: Codigo fuente en https://github.com/jorgrodri/jorgito-mcp, rama main; Dokploy debe usar Docker Compose desde ahi (motivo: necesitamos que Dokploy construya la imagen y rehaga el deploy con cada push) (descartado: subir el binario a mano al VPS)
- Volumen persistente en Dokploy: Dokploy usa Volume Mount con nombre memoria_data montado en /data; el compose expone 3000 (no publica el puerto del host) y ya no hay VOLUME en el Dockerfile (motivo: un VOLUME de Dockerfile crea un volumen anonimo nuevo en cada redeploy y borra la memoria) (descartado: Bind Mount con ruta en el host, o dejar el volumen anonimo)
- Cambios separados del conocimiento curado: cambios sera historial append-only; decisiones/lecciones/errores se deduplican y actualizan por clave natural (motivo: un cambio diario no debe pisar una regla duradera, pero debe poder consultarse despues) (descartado: sobrescribir el mismo registro de proyecto en cada cambio)

## Lecciones
- Servicio externo = proyecto propio, no hijo: Si otro sistema (ej. un scraper) vive en otro repo/OpenCode, registrarlo como proyecto independiente y consultarlo por nombre; solo vincular como hijo lo que realmente es parte del mismo sistema [mcp,proyectos,contexto]
- VOLUME en Dockerfile = datos temporales: No declarar VOLUME en el Dockerfile si la app se despliega con Dockerfile en Dokploy: usar Volume Mount con nombre en la UI. El puerto 3000 del host lo ocupa el panel de Dokploy, asi que el contenedor debe usar expose, no ports [dokploy,docker,volumen]
- PAT para git HTTPS: Basic, no Bearer: Para push por HTTPS con PAT usar http.extraHeader='Authorization: Basic base64(usuario:token)'. Bearer funciona para la REST API pero git smart HTTP responde 'invalid credentials' [git,github,auth]
- Git pide login de golpe: GCM perdió la credencial: Si git push empieza a pedir usuario/token, revisar cmdkey /list: la entrada git:https://github.com puede haberse borrado. Recuperar con 'gh auth token' (la sesion de GitHub CLI queda en hosts.yml + Credential Manager) y guardar con git config credential.helper 'store --file=.git/credentials'. Ese archivo vive dentro de .git y nunca se sube [git,github,auth]
- FTS5 no acepta alias en MATCH: En FTS5 usá memoria_fts MATCH ?1 y bm25(memoria_fts); con alias falla con 'no such column' [sqlite,fts5]
- DB fuera del cwd del cliente MCP: Un MCP stdio hereda el cwd del cliente: la DB debe resolverse por env o ruta absoluta, nunca por cwd [mcp,stdio,sqlite]
- Renombrar un MCP implica tres lugares: Cambiar el nombre de un MCP requiere actualizar mcp.servers.<nombre>, las instrucciones globales (AGENTS.md) y reiniciar la sesión para que el nuevo namespace de tools aparezca [mcp,opencode,config]
- String.replace cambia solo la primera coincidencia: Para renombrar todas las menciones en un archivo usá replaceAll (o regex /g); replace dejó el cuerpo de AGENTS.md con el nombre viejo [js,bug]

## Errores
- [resuelto] cannot find module or crate schemars (x1) causa: el derive JsonSchema referencia el crate schemars directamente => fix: agregar schemars como dependencia directa en Cargo.toml
- [resuelto] wrong number of arguments to function snippet() (x1) causa: snippet() de FTS5 requiere 6 argumentos (tabla, columna, inicio, fin, elipsis, tokens) => fix: snippet(memoria_fts, 3, '[', ']', '...', 16)
- [resuelto] no such column: f al usar MATCH con alias (x1) causa: FTS5 no acepta alias en MATCH/bm25 => fix: usar el nombre real de la tabla: memoria_fts MATCH ?1
- [resuelto] AGENTS.md quedó con el nombre viejo después del renombrado (x1) causa: String.replace solo reemplaza la primera ocurrencia y el título ya tenía el nombre nuevo => fix: usar replaceAll('MCP `memoria`','MCP `jorgito`') y verificar el archivo
- [resuelto] No se puede sobrescribir bin\memoria-mcp.exe estando en uso (x1) causa: OpenCode mantiene el proceso del MCP abierto y Windows bloquea el archivo => fix: publicar bin\memoria-mcp-v2.exe y apuntar el config al nuevo nombre
- [resuelto] remote: invalid credentials al hacer push con http.extraHeader Bearer (x1) causa: git smart HTTP no acepta el esquema Bearer con PAT; espera Basic usuario:token => fix: git -c http.extraHeader="Authorization: Basic <base64(usuario:pat)>" push -u origin main
- [resuelto] 403 Forbidden: Host header is not allowed en /mcp detras de Dokploy (x1) causa: rmcp valida el Host contra una allowlist que por defecto solo tiene localhost, 127.0.0.1 y ::1 (anti DNS-rebinding) => fix: StreamableHttpServerConfig::default().with_allowed_hosts(hosts) leyendo MCP_ALLOWED_HOSTS; en Compose agregar el dominio publico
- [resuelto] could not read Username for https://github.com / ventanas de login en cada push (x1) causa: Git Credential Manager no tenia credential guardada (target git:https://github.com ausente en cmdkey) => fix: gh auth token + git config credential.helper 'store --file=.git/credentials' con credencial local en .git
- [resuelto] memoria vacia (0 proyectos) despues de un redeploy (x1) causa: VOLUME [/data] en el Dockerfile genero un volumen anonimo nuevo por deploy => fix: quitar VOLUME del Dockerfile y crear Volume Mount memoria_data -> /data en Dokploy; luego re-migrar la DB

## Cambios recientes
sin cambios

## Skills usadas
sin skills

## Totales globales del VPS

proyectos: 12
decisiones: 10
lecciones: 12
errores: 12
cambios: 0
skills: 1
errores abiertos: 0

Errores recurrentes:
- x1 cannot find module or crate schemars => agregar schemars como dependencia directa en Cargo.toml [resuelto]
- x1 wrong number of arguments to function snippet() => snippet(memoria_fts, 3, '[', ']', '...', 16) [resuelto]
- x1 no such column: f al usar MATCH con alias => usar el nombre real de la tabla: memoria_fts MATCH ?1 [resuelto]
- x1 AGENTS.md quedó con el nombre viejo después del renombrado => usar replaceAll('MCP `memoria`','MCP `jorgito`') y verificar el archivo [resuelto]
- x1 No se puede sobrescribir bin\memoria-mcp.exe estando en uso => publicar bin\memoria-mcp-v2.exe y apuntar el config al nuevo nombre [resuelto]

## Cambios registrados para este proyecto

- cambio #1: Contexto completo multi-parte y vinculación padre/hijo activados en el VPS → una llamada trae todas las partes del sistema.
- cambio #2: Historial de cambios append-only y hook automático al cerrar sesión → cada cambio queda en memoria sin gastar tokens.

## Tools del servidor (según el código actual)

`proyecto_registrar`, `proyecto_listar`, `proyecto_ficha`, `proyecto_importar`,
`proyecto_vincular`, `cambio_registrar`, `endpoint_registrar`, `endpoint_listar`,
`decision_registrar`, `leccion_guardar`, `error_registrar`, `error_resolver`,
`error_eliminar`, `skill_registrar`, `skill_ranking`, `memoria_buscar`,
`memoria_buscar_semantica`, `memoria_para_tarea`, `memoria_stats`.

> El VPS ya tiene las 19 tools (verificado por HTTP). Si OpenCode no muestra alguna, correr `/reload` para refrescar la lista de tools del MCP.

## Estado de git

```
24bceff docs: memoria con cambios reales y VPS verificado
d5efeaa docs: estado real de la memoria de mcp-memoria en jorgito
9d73766 feat: historial de cambios por proyecto y registro automatico en el hook
50a05cd feat: sistemas multi-parte, contexto completo y vinculacion padre/hijo
```

## Lo que falta completar

1. Registrar `cerrajeria mendoza` como padre y sus partes: `frontend`, `backend`, `desktop`
   (con repo, URL, API, decisiones, errores, lecciones, skills y cambios).
2. Registrar el `scraper` como proyecto propio cuando se suba su repo y se le agregue el MCP
   en el otro OpenCode.
3. Completar `url_dev` / `url_docs` de `mcp-memoria` si llegan a existir.

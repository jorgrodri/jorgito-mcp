# jorgito — API, variables y despliegue

## Qué hace

MCP (Model Context Protocol) de memoria persistente para agentes. Guarda, por proyecto:
decisiones técnicas, lecciones reutilizables, errores con causa/fix y cuántas veces se
repitieron, endpoints de APIs con ejemplos de request/response, y qué skills funcionaron
(hay un ranking de efectividad).

El agente consulta antes de trabajar (`memoria_para_tarea`) y guarda al terminar.
Esto permite responder "¿qué hicimos en otro proyecto?" desde cualquier proyecto.

- Repo: https://github.com/jorgrodri/jorgito-mcp
- Stack: Rust 1.100 + rmcp 3.12.1 + SQLite (rusqlite, FTS5) + axum
- Artefacto: binario único, ~13 MB, sin runtime

## API / transportes

| Modo | Uso | Comando |
|---|---|---|
| stdio | local, OpenCode abre el proceso | `memoria-mcp.exe` (sin args) |
| HTTP | VPS / remoto | `jorgito --http` |

### Endpoints HTTP

| Ruta | Método | Auth | Respuesta |
|---|---|---|---|
| `/health` | GET | no | `200 ok` (healthcheck de Dokploy) |
| `/mcp` | POST | `Authorization: Bearer $MCP_TOKEN` | JSON-RPC sobre SSE (`text/event-stream`) |

Ejemplo de initialize:
```bash
curl -X POST https://TU-DOMINIO/mcp \
  -H "Authorization: Bearer $MCP_TOKEN" \
  -H 'Content-Type: application/json' \
  -H 'Accept: application/json, text/event-stream' \
  -d '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"cliente","version":"1"}}}'
```

### Resources

| URI | Qué devuelve |
|---|---|
| `jorgito://proyecto/<nombre>` | La ficha completa del proyecto en markdown. Si es un sistema padre, incluye también la ficha de cada parte. Los nombres con espacios van codificados (`%20`). |

Se listan con `resources/list` y se leen con `resources/read`. Sirven para que el cliente tenga el contexto sin gastar una tool call.

### Skills (SEP-2640)

El servidor expone el catálogo de skills de `SKILLS_DIR` con `skills/list`, `skills/get` y
`resources/directory/read`. Cada skill se sirve como `skill://<nombre>/SKILL.md` (más sus referencias).

- `SKILLS_DIR`: directorio del catálogo. Si falta: `~/.config/opencode/skills` si existe,
  `/data/skills` en Docker, o `./skills`.
- Tools: `skill_subir` (sube SKILL.md + referencias y recarga) y `skills_recargar`.

### Tools (15)

`global_guardar` / `global_listar` (contexto global del usuario), `proyecto_registrar` (con `proyecto_padre` y `tipo`), `proyecto_listar`, `proyecto_ficha`, `proyecto_importar`, `proyecto_vincular`,
`endpoint_registrar`, `endpoint_listar`, `decision_registrar`, `leccion_guardar`,
`error_registrar`, `error_resolver`, `skill_registrar`, `skill_ranking`,
`cambio_registrar` (historial append-only de cambios), `memoria_para_tarea` (contexto COMPLETO del sistema: cada parte con repo/API/errores/decisiones/lecciones/skills), `memoria_buscar`, `memoria_buscar_semantica` (embeddings / fallback offline, máx. 5 líneas), `memoria_para_tarea`, `memoria_stats`, `error_eliminar` (limpieza).

## Variables de entorno

| Variable | Default | Dónde | Para qué |
|---|---|---|---|
| `MCP_TOKEN` | — (obligatorio en HTTP) | Dokploy Environment + OpenCode header | Contraseña del endpoint; sin ella el server ni arranca en HTTP |
| `MCP_ALLOWED_HOSTS` | `localhost,127.0.0.1,::1` | Dokploy Environment | Lista blanca de Hosts (anti DNS-rebinding). Poner el dominio público, separado por comas |
| `MEMORIA_DB` | `/data/memoria.db` en Docker; junto al exe en local | Dokploy Environment / config local | Ruta del SQLite; siempre absoluta |
| `BIND_ADDR` | `0.0.0.0:3000` | Dokploy Environment | IP:puerto de escucha |
| `RUST_LOG` | `info` | Dokploy Environment | Nivel de log a stderr |
| `EMBEDDING_BASE_URL` | — | opcional | Endpoint OpenAI-compatible de embeddings; si falta, la búsqueda semántica usa sinónimos + similitud offline |
| `EMBEDDING_API_KEY` | — | opcional | Token del endpoint de embeddings |
| `EMBEDDING_MODEL` | `text-embedding-3-small` | opcional | Modelo de embeddings |

Importante: Dokploy compila con **Dockerfile**, no lee `docker-compose.yml`; esas variables
hay que cargarlas en la pestaña Environment de la app.

## Despliegue

Repo GitHub → Dokploy New Application (Source: Git) → rama `main` → Dockerfile →
puerto 3000 → dominio + SSL → Environment con las variables de arriba.
El Dockerfile usa cache mounts de BuildKit: el primer build tarda ~90 s, los siguientes segundos.

## Cliente remoto en OpenCode

```json
"mcp": { "servers": { "jorgito": {
  "type": "remote",
  "url": "https://TU-DOMINIO/mcp",
  "oauth": false,
  "headers": { "Authorization": "Bearer TU_MCP_TOKEN" }
}}}
```

## Backup / restore

Todo el estado es `memoria.db` en el volumen `/data`.
```bash
docker cp jorgito:/data/memoria.db ./memoria.db      # backup
docker cp ./memoria.db jorgito:/data/memoria.db      # restore (con la app parada)
```

## Hook automático (ahorro de tokens)

Plugin `~/.config/opencode/plugins/jorgito-memory` registrado en `opencode.json`:
- `tool.execute.after` guarda errores de herramientas en la memoria vía HTTP directo.
- `session.idle` guarda un resumen corto de la última respuesta.
No consume tokens del agente: el plugin llama al MCP por `fetch`. En `session.idle` registra un `cambio_registrar` (historial), no una lección: las lecciones son para reglas duraderas.

## Mejoras sugeridas (priorizadas)

1. **Backup automático**: cron en el VPS que copie `/data/memoria.db` a otro disco/S3; hoy solo hay copia manual.
2. **Rotación de token**: cambiar `MCP_TOKEN` periódicamente y guardarlo en Secrets Manager de Dokploy en vez de texto plano.
3. **Export/import desde el propio MCP**: tool `memoria_exportar` para migrar sin `docker cp`.
4. **Búsqueda semántica**: además de FTS5, embeddings para encontrar lecciones por significado, no solo palabras.
5. **Rate limiting + audit log**: quién consultó qué y cuántas veces, útil si se usa desde varias máquinas.
6. **Tool de salud**: `memoria_doctor` que detecte DB corrupta, FTS desincronizado y entradas duplicadas.
7. **Cierre automático de sesión**: hook `Stop` que guarde lecciones/errores del proyecto al terminar, sin depender de que el agente lo recuerde.
8. **Tags/etiquetas globales**: filtrar memoria por equipo, cliente o repositorio.

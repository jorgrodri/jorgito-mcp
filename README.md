# jorgito (memoria-mcp)

MCP (Model Context Protocol) de memoria persistente por proyecto, escrito en Rust.
Guarda qué se hizo en cada proyecto, cómo se hizo, qué errores aparecieron y cómo se
resolvieron, qué endpoints tiene cada API y qué skills funcionaron mejor.

## Stack

- Rust + [rmcp](https://github.com/modelcontextprotocol/rust-sdk) 3.x (SDK oficial)
- SQLite embebido + FTS5 (búsqueda con prefijos y sin acentos)
- Transporte stdio
- Binario único, sin runtime

## Compilar

```powershell
cargo build --release
Copy-Item target\release\memoria-mcp.exe bin\memoria-mcp.exe -Force
```

## Configurar en OpenCode

`~/.config/opencode/opencode.json`:

```json
"mcp": {
  "servers": {
    "jorgito": {
      "type": "local",
      "command": ["D:\\mcp-memoria\\bin\\memoria-mcp.exe"],
      "cwd": "D:\\mcp-memoria",
      "environment": { "MEMORIA_DB": "D:\\mcp-memoria\\memoria.db" }
    }
  }
}
```

Sin `MEMORIA_DB` usa `memoria.db` junto al ejecutable.

## Tools

| Tool | Para qué |
|---|---|
| `proyecto_registrar` | alta/edición: ruta, stack, resumen, repo, URL prod/dev/docs |
| `proyecto_listar` | inventario con cuánta memoria tiene cada proyecto |
| `proyecto_ficha` | dossier completo: endpoints, decisiones, lecciones, errores, skills |
| `proyecto_importar` | detecta stack por manifiestos (incluye monorepos) y registra |
| `endpoint_registrar` | método, ruta, request/response de ejemplo, auth |
| `endpoint_listar` | endpoints con URL completa resuelta |
| `decision_registrar` | qué se decidió, por qué y qué se descartó |
| `leccion_guardar` | regla reutilizable, con contexto, tags y confianza 1-5 |
| `error_registrar` | síntoma, causa y fix; deduplica e incrementa ocurrencias |
| `error_resolver` | marca resuelto y guarda el fix final |
| `skill_registrar` | skill usada + resultado: util / parcial / inutil |
| `skill_ranking` | efectividad por skill ("cuál es mejor") |
| `memoria_buscar` | búsqueda full-text en todo |
| `memoria_para_tarea` | recall previo: errores abiertos, lecciones, endpoints, mejores skills |
| `memoria_stats` | totales y errores más repetidos |

## Esquema

`proyectos` · `endpoints` · `decisiones` · `lecciones` · `errores` · `skills_usadas`
+ `memoria_fts` (FTS5, `unicode61 remove_diacritics 2`).

## Backup

El archivo `memoria.db` es todo el estado. Copialo con la app cerrada, o usá
`sqlite3 memoria.db ".backup backup.db"`.

## Variables

- `MEMORIA_DB`: ruta del archivo SQLite (default: junto al ejecutable).
- `RUST_LOG`: nivel de log a stderr (ej. `debug`).


## Despliegue en Dokploy

El servidor tiene dos modos: por defecto **stdio** (local) y `--http` (Streamable HTTP para VPS). El Dockerfile usa cache mounts de BuildKit para que los redeploys solo recompilen el código cambiado.
En HTTP la ruta es `/mcp`, exige `Authorization: Bearer $MCP_TOKEN` y expone `/health` público.

1. Subí este repo a GitHub.
2. Dokploy → **New Application** → Source: **Git** → repo, rama `main`, build type **Docker Compose** (usa `docker-compose.yml`, que ya crea el volumen `memoria_data`). Si elegís Dockerfile, agregá un volumen persistente en `/data`.
3. Environment: `MCP_TOKEN` (obligatorio), `MCP_ALLOWED_HOSTS` (dominio público, separado por comas), `MEMORIA_DB=/data/memoria.db`, `BIND_ADDR=0.0.0.0:3000`. Sin `MCP_ALLOWED_HOSTS` solo se aceptan hosts locales (protección anti-DNS-rebinding).
4. Dominio + SSL automático en Dokploy. El healthcheck apunta a `/health`.
5. **Importante:** configurá un volumen persistente montado en `/data` desde la UI de Dokploy (o usá Docker Compose, que ya crea `memoria_data`). Sin ese volumen, cada redeploy crea una DB nueva y se pierde la memoria.

### Cliente remoto en OpenCode

```json
"mcp": {
  "servers": {
    "jorgito": {
      "type": "remote",
      "url": "https://TU-DOMINIO/mcp",
      "oauth": false,
      "headers": { "Authorization": "Bearer TU_MCP_TOKEN" }
    }
  }
}
```

Si querés seguir en local, mantené la entrada `type: "local"` con el binario.

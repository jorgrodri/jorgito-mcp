# Instalar jorgito (MCP de memoria) en otro OpenCode

Repo: https://github.com/jorgrodri/jorgito-mcp
Servidor remoto: `https://services-shared-mcpjorgito-y4axt9-08e86b-185-176-254-166.sslip.io/mcp`
Nombre del servidor: `jorgito` (tools: `jorgito.proyecto_listar`, `jorgito.memoria_para_tarea`, `jorgito.proyecto_ficha`, etc.)

## Opción recomendada: servidor remoto (VPS / Dokploy)

1. Conseguí el token de acceso (está en el `.env` local de `D:\mcp-memoria`, clave `MCP_TOKEN`).
   **Nunca lo pongas en este repo ni en la memoria.** Exportalo como variable de entorno:

   ```powershell
   $env:JORGITO_TOKEN = "PEGAR_TOKEN_ACA"
   ```

2. Agregá esto en `~/.config/opencode/opencode.json` (global, para todos los proyectos):

   ```json
   "mcp": {
     "servers": {
       "jorgito": {
         "type": "remote",
         "url": "https://services-shared-mcpjorgito-y4axt9-08e86b-185-176-254-166.sslip.io/mcp",
         "oauth": false,
         "headers": {
           "Authorization": "Bearer {env:JORGITO_TOKEN}"
         }
       }
     }
   }
   ```

3. También podés usar el CLI: `opencode mcp add jorgito --global --url https://services-shared-mcpjorgito-y4axt9-08e86b-185-176-254-166.sslip.io/mcp`
   y después ajustar el header en el JSON.

4. Verificá con `opencode mcp list` y `/mcps` en el TUI. Probá `jorgito.proyecto_listar`: debe devolver los proyectos registrados.

## Opción local (sin VPS)

Requiere Rust 1.100+ en la otra máquina:

```powershell
git clone https://github.com/jorgrodri/jorgito-mcp.git
cd jorgito-mcp
cargo build --release
```

Config local en `opencode.json`:

```json
"jorgito": {
  "type": "local",
  "command": ["D:\\ruta\\jorgito-mcp\\target\\release\\memoria-mcp.exe"],
  "cwd": "D:\\ruta\\jorgito-mcp",
  "environment": { "MEMORIA_DB": "D:\\ruta\\jorgito-mcp\\memoria.db" }
}
```

El binario en modo local usa stdio; con `--http` levanta el servidor remoto (requiere `MCP_TOKEN` y `MCP_ALLOWED_HOSTS`).

## Instrucciones globales recomendadas

Copiar en `~/.config/opencode/AGENTS.md` del otro OpenCode las reglas de:
- consultar `memoria_para_tarea` antes de trabajar,
- `global_listar` / `memoria_brief` para "qué se ha hecho",
- guardar decisiones, lecciones, errores, skills, cambios, deploys y variables (sin secretos) al terminar.

Todo eso ya está resumido en las reglas globales `#11`, `#12` y `#13` dentro de `jorgito`; si el agente las lee, sabe cómo proceder.
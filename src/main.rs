use std::path::Path;
use std::sync::{Arc, Mutex};

use axum::{
    Router,
    extract::State,
    http::{HeaderMap, Request, StatusCode},
    middleware,
    response::Response,
    routing::get,
};
use rmcp::{
    ErrorData as McpError, RoleServer, ServerHandler, ServiceExt,
    handler::server::{router::tool::ToolRouter, skill_catalog::SkillCatalog, wrapper::Parameters},
    model::{
        GetSkillRequestParams, GetSkillResult, Implementation, ListResourcesResult,
        ListSkillsResult, PaginatedRequestParams, ReadResourceDirectoryRequestParams,
        ReadResourceDirectoryResult, ReadResourceRequestParams, ReadResourceResponse,
        ReadResourceResult, Resource, ResourceContents, ServerCapabilities, ServerConfig,
    },
    schemars::JsonSchema,
    service::RequestContext,
    tool, tool_handler, tool_router,
    transport::{
        StreamableHttpServerConfig, stdio,
        streamable_http_server::{StreamableHttpService, session::local::LocalSessionManager},
    },
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;

// ---------- argumentos ----------

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ProyectoArgs {
    /// Nombre corto y unico del proyecto
    pub nombre: String,
    /// Ruta local o repo
    pub ruta: Option<String>,
    /// Stack principal (ej: "Angular + Node + Postgres")
    pub stack: Option<String>,
    /// Resumen de una linea: que es y para que
    pub resumen: Option<String>,
    /// URL del repositorio
    pub repo: Option<String>,
    /// URL de produccion (ej: https://miapp.com)
    pub url_prod: Option<String>,
    /// URL de desarrollo o staging (ej: http://localhost:3000)
    pub url_dev: Option<String>,
    /// URL de documentacion o panel
    pub url_docs: Option<String>,
    /// Proyecto padre si es parte de un sistema (ej: cerrajeria mendoza)
    pub proyecto_padre: Option<String>,
    /// Tipo: frontend | backend | desktop | scraper | servicio
    pub tipo: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct FichaArgs {
    /// Nombre del proyecto
    pub nombre: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DecisionArgs {
    /// Proyecto donde se tomo la decision
    pub proyecto: String,
    /// Titulo corto de la decision
    pub titulo: String,
    /// Que se decidio hacer
    pub decision: String,
    /// Por que (trade-offs, restricciones)
    pub motivo: Option<String>,
    /// Alternativas que se descartaron
    pub alternativas: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct LeccionArgs {
    /// Proyecto al que aplica (vacio = leccion general)
    pub proyecto: Option<String>,
    /// Titulo corto y buscable
    pub titulo: String,
    /// La regla reutilizable que hay que recordar
    pub leccion: String,
    /// Que paso / en que situacion se aprendio
    pub contexto: Option<String>,
    /// Tags separados por coma
    pub tags: Option<String>,
    /// Confianza 1-5 (default 3)
    pub confianza: Option<i64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ErrorArgs {
    /// Sintoma observable (mensaje de error normalizado)
    pub sintoma: String,
    /// Stack donde ocurrio (ej: "sqlite", "nextjs", "docker")
    pub stack: Option<String>,
    /// Causa raiz
    pub causa: Option<String>,
    /// Solucion aplicada
    pub solucion: Option<String>,
    pub proyecto: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ResolverArgs {
    /// Sintoma registrado
    pub sintoma: String,
    pub stack: Option<String>,
    /// Solucion final (opcional si ya estaba)
    pub solucion: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SkillArgs {
    /// Nombre/id de la skill
    pub skill: String,
    /// util | parcial | inutil
    pub resultado: Option<String>,
    pub proyecto: Option<String>,
    /// Para que se uso y como salio
    pub nota: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RestaurarArgs {
    /// Contenido base64 devuelto por memoria_backup
    pub datos: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SkillFile {
    /// Ruta relativa dentro de la skill (ej: references/guia.md)
    pub ruta: String,
    /// Contenido de texto del archivo
    pub contenido: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SkillSubirArgs {
    /// Nombre de la skill (carpeta)
    pub nombre: String,
    /// Archivos a subir; SKILL.md es obligatorio
    pub archivos: Vec<SkillFile>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DeployArgs {
    pub proyecto: String,
    /// plataforma: dokploy | docker | local | otro
    pub plataforma: String,
    /// Que se desplego (rama, commit, servicio)
    pub que: String,
    /// Dominio o URL publica (opcional)
    pub dominio: Option<String>,
    /// Comando o pasos del deploy (opcional)
    pub comando: Option<String>,
    /// Resultado: ok | fallido | parcial
    pub resultado: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct VariableArgs {
    pub proyecto: String,
    /// Nombre de la variable
    pub nombre: String,
    /// Valor SOLO si no es secreto (URL, IP, puerto). Para tokens/secrets dejar vacio.
    pub valor: Option<String>,
    pub proposito: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct BuildArgs {
    pub proyecto: String,
    /// Comando de build o arranque
    pub comando: String,
    /// Para que sirve
    pub proposito: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SoloProyectoArgs {
    pub proyecto: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AuditarArgs {
    /// Proyecto a auditar
    pub proyecto: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct BriefArgs {
    /// Proyecto (si tiene partes, trae el brief de cada una)
    pub proyecto: String,
    /// Texto compacto del resumen (solo en contexto_actualizar)
    pub texto: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EliminarArgs {
    /// tipo: decision | leccion | error | cambio | skill | endpoint | global
    pub tipo: String,
    /// Id de la entrada
    pub id: i64,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GlobalArgs {
    /// categoria: preferencia | estrategia | anti-patron | flujo | herramienta
    pub categoria: String,
    /// Titulo corto y buscable
    pub titulo: String,
    /// Contenido de la regla global
    pub contenido: String,
    /// Tags separados por coma
    pub tags: Option<String>,
    /// Confianza 1-5 (default 4)
    pub confianza: Option<i64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GlobalListArgs {
    /// Filtrar por categoria (opcional)
    pub categoria: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CambioArgs {
    /// Proyecto donde ocurrio el cambio
    pub proyecto: String,
    /// Que se cambio, en una o dos lineas
    pub resumen: String,
    /// Archivos o areas tocadas (opcional)
    pub archivos: Option<String>,
    /// Impacto o resultado (opcional)
    pub impacto: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct VincularArgs {
    /// Proyecto hijo
    pub hijo: String,
    /// Proyecto padre (sistema)
    pub padre: String,
    /// Tipo del hijo: frontend | backend | desktop | scraper
    pub tipo: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct BorrarErrorArgs {
    /// Sintoma exacto del error a borrar
    pub sintoma: String,
    /// Stack del error (opcional)
    pub stack: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RankingArgs {
    /// Filtrar por proyecto (opcional)
    pub proyecto: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct BuscarArgs {
    /// Texto libre a buscar
    pub consulta: String,
    /// Filtrar por tipo: proyecto | decision | leccion | error | skill
    pub tipo: Option<String>,
    /// Filtrar por proyecto
    pub proyecto: Option<String>,
    /// Maximo de resultados (default 10)
    pub limite: Option<i64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct TareaArgs {
    /// Proyecto actual (opcional)
    pub proyecto: Option<String>,
    /// Stack o tecnologia a usar (opcional)
    pub stack: Option<String>,
    /// Que se va a hacer (opcional)
    pub consulta: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EndpointArgs {
    /// Proyecto al que pertenece
    pub proyecto: String,
    /// Nombre corto (ej: "login", "listar clientes")
    pub nombre: String,
    /// Metodo HTTP (GET, POST, PUT, DELETE...)
    pub metodo: Option<String>,
    /// Ruta relativa (ej: /api/clientes) o URL completa
    pub ruta: String,
    /// Que hace y para que sirve
    pub descripcion: Option<String>,
    /// Ejemplo de request (JSON o texto)
    pub request: Option<String>,
    /// Ejemplo de respuesta (JSON o texto)
    pub response: Option<String>,
    /// Auth requerida (ej: "Bearer JWT", "ninguna")
    pub auth: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EndpointsArgs {
    /// Proyecto
    pub proyecto: String,
    /// Filtrar por texto (metodo, ruta o nombre)
    pub filtro: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SemanticaArgs {
    /// Texto libre: se busca por significado, no solo por palabras exactas
    pub consulta: String,
    /// Maximo de resultados (default 5, maximo 10)
    pub limite: Option<i64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ImportarArgs {
    /// Ruta de una carpeta de proyecto
    pub ruta: String,
}

// ---------- servidor ----------

#[derive(Clone)]
pub struct Memoria {
    db: Arc<Mutex<Connection>>,
    skills: Arc<SkillCatalog>,
    tool_router: ToolRouter<Self>,
}

fn skills_dir() -> std::path::PathBuf {
    if let Ok(d) = std::env::var("SKILLS_DIR") {
        return std::path::PathBuf::from(d);
    }
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_default();
    let opencode = Path::new(&home).join(".config").join("opencode").join("skills");
    if opencode.is_dir() {
        return opencode;
    }
    if Path::new("/data").is_dir() {
        return std::path::PathBuf::from("/data/skills");
    }
    std::path::PathBuf::from("skills")
}

fn uri_encode(s: &str) -> String {
    s.chars().map(|c| match c {
        ' ' => "%20".to_string(),
        '%' => "%25".to_string(),
        '#' => "%23".to_string(),
        '/' => "%2F".to_string(),
        c => c.to_string(),
    }).collect()
}

fn uri_decode(s: &str) -> String {
    s.replace("%2F", "/").replace("%23", "#").replace("%20", " ").replace("%25", "%")
}

fn fts_query(raw: &str) -> String {
    let terms: Vec<String> = raw
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(|t| format!("{}*", t.to_lowercase()))
        .collect();
    terms.join(" OR ")
}

fn lines(rows: Result<Vec<String>, String>, empty: &str) -> String {
    match rows {
        Ok(v) if v.is_empty() => empty.to_string(),
        Ok(v) => v.join("\n"),
        Err(e) => format!("error: {}", e),
    }
}

fn query_lines<F>(
    db: &Connection,
    sql: &str,
    p: &[&dyn rusqlite::ToSql],
    f: F,
) -> Result<Vec<String>, String>
where
    F: Fn(&rusqlite::Row) -> rusqlite::Result<String>,
{
    let mut st = db.prepare(sql).map_err(|e| e.to_string())?;
    let rows = st.query_map(p, f).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| e.to_string())?);
    }
    Ok(out)
}

fn fts_sync(
    db: &Connection,
    tipo: &str,
    id: i64,
    proyecto: Option<&str>,
    contenido: &str,
) -> rusqlite::Result<()> {
    db.execute(
        "DELETE FROM memoria_fts WHERE tipo=?1 AND ref_id=?2",
        params![tipo, id],
    )?;
    db.execute(
        "INSERT INTO memoria_fts(tipo, ref_id, proyecto, contenido) VALUES(?1,?2,?3,?4)",
        params![tipo, id, proyecto, contenido],
    )?;
    Ok(())
}

impl Memoria {
    pub fn new(path: &str) -> anyhow::Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
            PRAGMA busy_timeout = 5000;

            CREATE TABLE IF NOT EXISTS proyectos(
              id INTEGER PRIMARY KEY,
              nombre TEXT UNIQUE NOT NULL,
              ruta TEXT, stack TEXT, resumen TEXT, repo TEXT,
              url_prod TEXT, url_dev TEXT, url_docs TEXT,
              estado TEXT DEFAULT 'activo',
              creado TEXT DEFAULT (datetime('now')),
              actualizado TEXT DEFAULT (datetime('now'))
            );
            CREATE TABLE IF NOT EXISTS decisiones(
              id INTEGER PRIMARY KEY,
              proyecto TEXT NOT NULL,
              titulo TEXT NOT NULL,
              decision TEXT NOT NULL,
              motivo TEXT, alternativas TEXT,
              creado TEXT DEFAULT (datetime('now'))
            );
            CREATE TABLE IF NOT EXISTS lecciones(
              id INTEGER PRIMARY KEY,
              proyecto TEXT, titulo TEXT NOT NULL,
              contexto TEXT, leccion TEXT NOT NULL, tags TEXT,
              confianza INTEGER DEFAULT 3,
              creado TEXT DEFAULT (datetime('now'))
            );
            CREATE TABLE IF NOT EXISTS errores(
              id INTEGER PRIMARY KEY,
              sintoma TEXT NOT NULL, stack TEXT,
              causa TEXT, solucion TEXT, proyecto TEXT,
              ocurrencias INTEGER DEFAULT 1,
              resuelto INTEGER DEFAULT 0,
              creado TEXT DEFAULT (datetime('now')),
              ultimo TEXT DEFAULT (datetime('now')),
              UNIQUE(sintoma, stack)
            );
            CREATE TABLE IF NOT EXISTS deploys(
              id INTEGER PRIMARY KEY, proyecto TEXT NOT NULL, plataforma TEXT NOT NULL,
              que TEXT NOT NULL, dominio TEXT, comando TEXT, resultado TEXT,
              creado TEXT DEFAULT (datetime('now'))
            );
            CREATE TABLE IF NOT EXISTS variables_entorno(
              id INTEGER PRIMARY KEY, proyecto TEXT NOT NULL, nombre TEXT NOT NULL,
              valor TEXT, proposito TEXT, creado TEXT DEFAULT (datetime('now')),
              UNIQUE(proyecto, nombre)
            );
            CREATE TABLE IF NOT EXISTS builds(
              id INTEGER PRIMARY KEY, proyecto TEXT NOT NULL, comando TEXT NOT NULL,
              proposito TEXT, creado TEXT DEFAULT (datetime('now'))
            );
            CREATE TABLE IF NOT EXISTS global_ctx(
              id INTEGER PRIMARY KEY,
              categoria TEXT NOT NULL,
              titulo TEXT NOT NULL,
              contenido TEXT NOT NULL,
              tags TEXT, confianza INTEGER DEFAULT 4,
              creado TEXT DEFAULT (datetime('now')),
              UNIQUE(categoria, titulo)
            );
            CREATE TABLE IF NOT EXISTS cambios(
              id INTEGER PRIMARY KEY,
              proyecto TEXT NOT NULL,
              resumen TEXT NOT NULL,
              archivos TEXT, impacto TEXT,
              creado TEXT DEFAULT (datetime('now'))
            );
            CREATE TABLE IF NOT EXISTS skills_usadas(
              id INTEGER PRIMARY KEY,
              skill TEXT NOT NULL, proyecto TEXT, resultado TEXT, nota TEXT,
              creado TEXT DEFAULT (datetime('now'))
            );
            CREATE TABLE IF NOT EXISTS endpoints(
              id INTEGER PRIMARY KEY,
              proyecto TEXT NOT NULL,
              nombre TEXT NOT NULL,
              metodo TEXT DEFAULT 'GET',
              ruta TEXT NOT NULL,
              descripcion TEXT,
              request TEXT, response TEXT, auth TEXT,
              estado TEXT DEFAULT 'activo',
              creado TEXT DEFAULT (datetime('now')),
              actualizado TEXT DEFAULT (datetime('now')),
              UNIQUE(proyecto, metodo, ruta)
            );
            CREATE VIRTUAL TABLE IF NOT EXISTS memoria_fts
              USING fts5(tipo, ref_id UNINDEXED, proyecto UNINDEXED, contenido,
                         tokenize='unicode61 remove_diacritics 2');
            "#,
        )?;
        for (col, ty) in [("url_prod", "TEXT"), ("url_dev", "TEXT"), ("url_docs", "TEXT"), ("proyecto_padre", "TEXT"), ("tipo", "TEXT"), ("brief", "TEXT")] {
            let n: i64 = conn.query_row(
                "SELECT count(*) FROM pragma_table_info('proyectos') WHERE name=?1",
                params![col], |r| r.get(0)).unwrap_or(0);
            if n == 0 {
                conn.execute_batch(&format!("ALTER TABLE proyectos ADD COLUMN {} {}", col, ty))?;
            }
        }
        let dir = skills_dir();
        std::fs::create_dir_all(&dir).ok();
        let skills = SkillCatalog::from_dir(&dir).map_err(|e| anyhow::anyhow!("skills: {:?}", e))?;
        tracing::info!("skills en {} ({} recursos)", dir.display(), skills.resources().len());
        Ok(Self {
            db: Arc::new(Mutex::new(conn)),
            skills: Arc::new(skills),
            tool_router: Self::tool_router(),
        })
    }
}


fn norm(s: &str) -> String {
    s.to_lowercase().chars().map(|c| match c {
        'á'|'à'|'ä'|'â'|'ã' => 'a', 'é'|'è'|'ë'|'ê' => 'e',
        'í'|'ì'|'ï'|'î' => 'i', 'ó'|'ò'|'ö'|'ô'|'õ' => 'o',
        'ú'|'ù'|'ü'|'û' => 'u', 'ñ' => 'n', 'ç' => 'c',
        _ => c,
    }).filter(|c| c.is_alphanumeric() || *c == ' ').collect::<String>()
       .split_whitespace().collect::<Vec<_>>().join(" ")
}

fn expandir(q: &str) -> Vec<String> {
    let mut out: Vec<String> = q.split_whitespace().map(|s| s.to_string()).collect();
    const SIN: &[(&str, &[&str])] = &[
        ("error", &["fallo", "bug", "excepcion", "problema", "crash", "falla"]),
        ("api", &["endpoint", "ruta", "http", "rest", "servicio"]),
        ("guardar", &["persistir", "almacenar", "db", "sqlite", "memoria"]),
        ("lento", &["lentitud", "performance", "rendimiento", "lencia", "tiempo"]),
        ("login", &["autenticar", "auth", "token", "sesion", "jwt"]),
        ("base", &["datos", "postgres", "sql", "consulta", "tabla"]),
        ("deploy", &["despliegue", "dokploy", "docker", "servidor", "vps"]),
        ("pantalla", &["ui", "frontend", "vista", "interfaz", "componente"]),
        ("probar", &["test", "prueba", "verificar", "testing"]),
        ("pago", &["billing", "factura", "cobro", "stripe"]),
    ];
    for w in q.split_whitespace() {
        for (k, sin) in SIN {
            if k.starts_with(w) || w.starts_with(k) || sin.iter().any(|s| s.starts_with(w)) {
                for s in *sin { out.push((*s).to_string()); }
            }
        }
    }
    out.sort(); out.dedup(); out
}

fn trigramas(s: &str) -> std::collections::HashSet<String> {
    let t: Vec<char> = s.chars().collect();
    if t.len() < 3 { return std::collections::HashSet::new(); }
    (0..t.len()-2).map(|i| t[i..i+3].iter().collect::<String>()).collect()
}

fn similitud(a: &str, b: &str) -> f64 {
    let aa: Vec<&str> = a.split_whitespace().collect();
    let bb: Vec<&str> = b.split_whitespace().collect();
    if aa.is_empty() || bb.is_empty() { return 0.0; }
    let common = aa.iter().filter(|w| bb.contains(w)).count();
    let jaccard = common as f64 / aa.iter().chain(bb.iter()).collect::<std::collections::HashSet<_>>().len() as f64;
    let ta = trigramas(a); let tb = trigramas(b);
    let inter = ta.intersection(&tb).count() as f64;
    let uni = ta.union(&tb).count().max(1) as f64;
    0.55 * jaccard + 0.45 * (inter / uni)
}

fn coseno(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    let dot: f64 = (0..n).map(|i| a[i] * b[i]).sum();
    let na: f64 = a.iter().map(|x| x*x).sum::<f64>().sqrt();
    let nb: f64 = b.iter().map(|x| x*x).sum::<f64>().sqrt();
    if na == 0.0 || nb == 0.0 { 0.0 } else { dot / (na * nb) }
}

#[tool_router]
impl Memoria {
    #[tool(description = "Registra o actualiza un proyecto: nombre, ruta, stack, resumen y repo")]
    fn proyecto_registrar(&self, Parameters(a): Parameters<ProyectoArgs>) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        db.execute(
            "INSERT INTO proyectos(nombre, ruta, stack, resumen, repo, url_prod, url_dev, url_docs, proyecto_padre, tipo)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
             ON CONFLICT(nombre) DO UPDATE SET
               ruta=coalesce(excluded.ruta, ruta),
               stack=coalesce(excluded.stack, stack),
               resumen=coalesce(excluded.resumen, resumen),
               repo=coalesce(excluded.repo, repo),
               url_prod=coalesce(excluded.url_prod, url_prod),
               url_dev=coalesce(excluded.url_dev, url_dev),
               url_docs=coalesce(excluded.url_docs, url_docs),
               proyecto_padre=coalesce(excluded.proyecto_padre, proyecto_padre),
               tipo=coalesce(excluded.tipo, tipo),
               actualizado=datetime('now')",
            params![a.nombre, a.ruta, a.stack, a.resumen, a.repo, a.url_prod, a.url_dev, a.url_docs, a.proyecto_padre, a.tipo],
        ).map_err(|e| e.to_string())?;
        let id: i64 = db.query_row("SELECT id FROM proyectos WHERE nombre=?1", params![a.nombre], |r| r.get(0)).map_err(|e| e.to_string())?;
        let contenido = format!("{} {} {}", a.nombre, a.stack.unwrap_or_default(), a.resumen.clone().unwrap_or_default());
        fts_sync(&db, "proyecto", id, Some(&a.nombre), &contenido).map_err(|e| e.to_string())?;
        Ok(format!("proyecto '{}' registrado", a.nombre))
    }

    #[tool(description = "Lista los proyectos registrados con stack, resumen y cantidad de memoria acumulada")]
    fn proyecto_listar(&self) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        let rows = query_lines(&db,
            "SELECT case when p.proyecto_padre IS NULL then p.nombre else p.proyecto_padre || '/' || coalesce(p.tipo, p.nombre) end,
                    coalesce(p.stack,'-'), coalesce(p.resumen,'-'),
                    (SELECT count(*) FROM lecciones l WHERE l.proyecto=p.nombre),
                    (SELECT count(*) FROM errores e WHERE e.proyecto=p.nombre),
                    (SELECT count(*) FROM skills_usadas s WHERE s.proyecto=p.nombre),
                    (SELECT count(*) FROM decisiones d WHERE d.proyecto=p.nombre)
             FROM proyectos p ORDER BY p.actualizado DESC", &[],
            |r| Ok(format!("- {} [{}] {} | {} lecciones, {} errores, {} decisiones, {} skills",
                r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?, r.get::<_, i64>(4)?, r.get::<_, i64>(6)?, r.get::<_, i64>(5)?)));
        Ok(lines(rows, "sin proyectos registrados"))
    }

    fn ficha_texto(db: &Connection, nombre: &str) -> Result<String, String> {
        let p = nombre.to_string();
        let (ruta, stack, resumen, repo, url_prod, url_dev, url_docs, padre, tipo, estado, creado): (Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, String, String) =
            db.query_row("SELECT ruta, stack, resumen, repo, url_prod, url_dev, url_docs, proyecto_padre, tipo, estado, creado FROM proyectos WHERE nombre=?1", params![p], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?))
            }).map_err(|_| format!("proyecto '{}' no existe", nombre))?;

        let mut out = vec![
            format!("# {}", nombre),
            format!("ruta: {} | stack: {} | estado: {} | desde: {}", ruta.unwrap_or_else(|| "-".into()), stack.unwrap_or_else(|| "-".into()), estado, creado),
            format!("resumen: {}", resumen.unwrap_or_else(|| "-".into())),
            format!("repo: {}", repo.unwrap_or_else(|| "-".into())),
            format!("url prod: {} | dev: {} | docs: {}",
                url_prod.unwrap_or_else(|| "-".into()),
                url_dev.unwrap_or_else(|| "-".into()),
                url_docs.unwrap_or_else(|| "-".into())),
            format!(" padre: {} | tipo: {}", padre.clone().unwrap_or_else(|| "-".into()), tipo.unwrap_or_else(|| "-".into())),
            String::new(), "## Proyectos relacionados".into(),
        ];
        out.push(lines(query_lines(&db,
            "SELECT coalesce(tipo,'-'), nombre, coalesce(stack,'-'), coalesce(url_prod,'-') FROM proyectos WHERE proyecto_padre=?1 ORDER BY tipo, nombre",
            &[&p], |r| Ok(format!("- [{}] {}: {} | {}",
                r.get::<_,String>(0)?, r.get::<_,String>(1)?, r.get::<_,String>(2)?, r.get::<_,String>(3)?))), "sin subproyectos"));
        if let Some(padre) = &padre {
            out.push(lines(query_lines(&db,
                "SELECT nombre, coalesce(stack,'-'), coalesce(url_prod,'-') FROM proyectos WHERE nombre=?1", &[padre],
                |r| Ok(format!("- padre {}: {} | {}", r.get::<_,String>(0)?, r.get::<_,String>(1)?, r.get::<_,String>(2)?))), ""));
        }
        out.push(String::new()); out.push("## Endpoints / API".into());
        out.push(lines(query_lines(&db,
            "SELECT metodo, ruta, nombre, coalesce(descripcion,''), coalesce(auth,'-') FROM endpoints WHERE proyecto=?1 ORDER BY ruta",
            &[&p], |r| Ok(format!("- {} {} = {} | {} | auth: {}",
                r.get::<_,String>(0)?, r.get::<_,String>(1)?, r.get::<_,String>(2)?, r.get::<_,String>(3)?, r.get::<_,String>(4)?))), "sin endpoints registrados"));
        out.push(String::new()); out.push("## Decisiones (como se hizo)".into());
        out.push(lines(query_lines(&db,
            "SELECT titulo, decision, coalesce(motivo,'-'), coalesce(alternativas,'-') FROM decisiones WHERE proyecto=?1 ORDER BY creado",
            &[&p], |r| Ok(format!("- {}: {} (motivo: {}) (descartado: {})",
                r.get::<_,String>(0)?, r.get::<_,String>(1)?, r.get::<_,String>(2)?, r.get::<_,String>(3)?))), "sin decisiones"));
        out.push(String::new()); out.push("## Lecciones".into());
        out.push(lines(query_lines(&db,
            "SELECT titulo, leccion, coalesce(tags,'') FROM lecciones WHERE proyecto=?1 OR proyecto IS NULL ORDER BY confianza DESC, creado DESC",
            &[&p], |r| Ok(format!("- {}: {} [{}]", r.get::<_,String>(0)?, r.get::<_,String>(1)?, r.get::<_,String>(2)?))), "sin lecciones"));
        out.push(String::new()); out.push("## Errores".into());
        out.push(lines(query_lines(&db,
            "SELECT sintoma, ocurrencias, resuelto, coalesce(causa,'-'), coalesce(solucion,'-') FROM errores WHERE proyecto=?1 ORDER BY resuelto, ocurrencias DESC",
            &[&p], |r| Ok(format!("- [{}] {} (x{}) causa: {} => fix: {}",
                if r.get::<_,i64>(2)? == 1 { "resuelto" } else { "abierto" },
                r.get::<_,String>(0)?, r.get::<_,i64>(1)?, r.get::<_,String>(3)?, r.get::<_,String>(4)?))), "sin errores"));
        out.push(String::new()); out.push("## Deploy".into());
        out.push(lines(query_lines(&db,
            "SELECT plataforma, que, coalesce(dominio,'-'), coalesce(resultado,'-'), date(creado) FROM deploys WHERE proyecto=?1 ORDER BY creado DESC",
            &[&p], |r| Ok(format!("- [{}] {} | {} | {} | {}", r.get::<_,String>(3)?, r.get::<_,String>(0)?, r.get::<_,String>(1)?, r.get::<_,String>(2)?, r.get::<_,String>(4)?))), "sin deploys"));
        out.push(String::new()); out.push("## Variables de entorno (nombres y valores no secretos)".into());
        out.push(lines(query_lines(&db,
            "SELECT nombre, CASE WHEN valor IS NULL OR valor='' THEN '(secreto: valor no guardado)' ELSE valor END, coalesce(proposito,'-') FROM variables_entorno WHERE proyecto=?1 ORDER BY nombre",
            &[&p], |r| Ok(format!("- {}={} | {}", r.get::<_,String>(0)?, r.get::<_,String>(1)?, r.get::<_,String>(2)?))), "sin variables"));
        out.push(String::new()); out.push("## Build / arranque".into());
        out.push(lines(query_lines(&db,
            "SELECT comando, coalesce(proposito,'-') FROM builds WHERE proyecto=?1 ORDER BY creado DESC",
            &[&p], |r| Ok(format!("- {} | {}", r.get::<_,String>(0)?, r.get::<_,String>(1)?))), "sin builds"));
        out.push(String::new()); out.push("## Cambios recientes".into());
        out.push(lines(query_lines(&db,
            "SELECT substr(resumen,1,180), coalesce(impacto,'') FROM cambios WHERE proyecto=?1 ORDER BY creado DESC, id DESC LIMIT 5",
            &[&p], |r| Ok(format!("- {} {}", r.get::<_,String>(0)?, r.get::<_,String>(1)?))), "sin cambios"));
        out.push(String::new()); out.push("## Skills usadas".into());
        out.push(lines(query_lines(&db,
            "SELECT skill, coalesce(resultado,'-'), coalesce(nota,'') FROM skills_usadas WHERE proyecto=?1 ORDER BY creado DESC",
            &[&p], |r| Ok(format!("- {} [{}] {}", r.get::<_,String>(0)?, r.get::<_,String>(1)?, r.get::<_,String>(2)?))), "sin skills"));
        Ok(out.join("\n"))
    }

    #[tool(description = "Ficha completa de un proyecto: datos, decisiones, lecciones, errores y skills usadas")]
    fn proyecto_ficha(&self, Parameters(a): Parameters<FichaArgs>) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        Self::ficha_texto(&db, &a.nombre)
    }

    #[tool(description = "Registra una decision de arquitectura o implementacion: que se hizo, por que y que se descarto")]
    fn decision_registrar(&self, Parameters(a): Parameters<DecisionArgs>) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        let previa: Option<i64> = db.query_row(
            "SELECT id FROM decisiones WHERE proyecto=?1 AND titulo=?2",
            params![a.proyecto, a.titulo], |r| r.get(0)).optional().map_err(|e| e.to_string())?;
        let id = if let Some(id) = previa {
            db.execute("UPDATE decisiones SET decision=?2, motivo=?3, alternativas=?4 WHERE id=?1",
                params![id, a.decision, a.motivo, a.alternativas]).map_err(|e| e.to_string())?;
            id
        } else {
            db.execute("INSERT INTO decisiones(proyecto, titulo, decision, motivo, alternativas) VALUES(?1,?2,?3,?4,?5)",
                params![a.proyecto, a.titulo, a.decision, a.motivo, a.alternativas]).map_err(|e| e.to_string())?;
            db.last_insert_rowid()
        };
        let contenido = format!("{} {} {}", a.titulo, a.decision, a.motivo.clone().unwrap_or_default());
        fts_sync(&db, "decision", id, Some(&a.proyecto), &contenido).map_err(|e| e.to_string())?;
        db.execute("UPDATE proyectos SET actualizado=datetime('now') WHERE nombre=?1", params![a.proyecto]).ok();
        Ok(format!("decision #{} {} en '{}'", id, if previa.is_some() { "actualizada" } else { "registrada" }, a.proyecto))
    }

    #[tool(description = "Guarda una leccion reutilizable: que se aprendio, en que contexto y cuando aplica")]
    fn leccion_guardar(&self, Parameters(a): Parameters<LeccionArgs>) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        let confianza = a.confianza.unwrap_or(3).clamp(1, 5);
        let previa: Option<i64> = db.query_row(
            "SELECT id FROM lecciones WHERE proyecto IS ?1 AND titulo=?2",
            params![a.proyecto, a.titulo], |r| r.get(0)).optional().map_err(|e| e.to_string())?;
        let id = if let Some(id) = previa {
            db.execute("UPDATE lecciones SET leccion=?2, contexto=coalesce(?3, contexto), tags=coalesce(?4, tags), confianza=?5 WHERE id=?1",
                params![id, a.leccion, a.contexto, a.tags, confianza]).map_err(|e| e.to_string())?;
            id
        } else {
            db.execute("INSERT INTO lecciones(proyecto, titulo, contexto, leccion, tags, confianza) VALUES(?1,?2,?3,?4,?5,?6)",
                params![a.proyecto, a.titulo, a.contexto, a.leccion, a.tags, confianza]).map_err(|e| e.to_string())?;
            db.last_insert_rowid()
        };
        let contenido = format!("{} {} {} {}", a.titulo, a.contexto.clone().unwrap_or_default(), a.leccion, a.tags.clone().unwrap_or_default());
        fts_sync(&db, "leccion", id, a.proyecto.as_deref(), &contenido).map_err(|e| e.to_string())?;
        if let Some(p) = &a.proyecto {
            db.execute("UPDATE proyectos SET actualizado=datetime('now') WHERE nombre=?1", params![p]).ok();
        }
        Ok(format!("leccion #{} {}", id, if previa.is_some() { "actualizada" } else { "guardada" }))
    }

    #[tool(description = "Registra un error con causa y solucion. Si ya existe el mismo sintoma y stack, incrementa ocurrencias")]
    fn error_registrar(&self, Parameters(a): Parameters<ErrorArgs>) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        let stack = a.stack.clone().unwrap_or_else(|| "general".to_string());
        db.execute(
            "INSERT INTO errores(sintoma, stack, causa, solucion, proyecto, resuelto) VALUES(?1,?2,?3,?4,?5,?6)
             ON CONFLICT(sintoma, stack) DO UPDATE SET
               ocurrencias = ocurrencias + 1,
               ultimo = datetime('now'),
               causa = coalesce(excluded.causa, causa),
               solucion = coalesce(excluded.solucion, solucion),
               resuelto = max(resuelto, excluded.resuelto)",
            params![a.sintoma, stack, a.causa, a.solucion, a.proyecto, if a.solucion.is_some() { 1 } else { 0 }],
        ).map_err(|e| e.to_string())?;
        let (id, ocurrencias, resuelto): (i64, i64, i64) = db.query_row(
            "SELECT id, ocurrencias, resuelto FROM errores WHERE sintoma=?1 AND stack=?2",
            params![a.sintoma, stack], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        ).map_err(|e| e.to_string())?;
        let contenido = format!("{} {} {}", a.sintoma, a.causa.clone().unwrap_or_default(), a.solucion.clone().unwrap_or_default());
        fts_sync(&db, "error", id, a.proyecto.as_deref(), &contenido).map_err(|e| e.to_string())?;
        Ok(format!("error #{} guardado (x{}, {})", id, ocurrencias, if resuelto == 1 { "resuelto" } else { "abierto" }))
    }

    #[tool(description = "Marca un error como resuelto y guarda la solucion final")]
    fn error_resolver(&self, Parameters(a): Parameters<ResolverArgs>) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        let stack = a.stack.unwrap_or_else(|| "general".to_string());
        let n = db.execute(
            "UPDATE errores SET resuelto=1, solucion=coalesce(?3, solucion), ultimo=datetime('now') WHERE sintoma=?1 AND stack=?2",
            params![a.sintoma, stack, a.solucion],
        ).map_err(|e| e.to_string())?;
        if n == 0 { return Err("no existe ese error registrado".into()); }
        Ok(format!("error marcado como resuelto ({} fila/s)", n))
    }


    #[tool(description = "Guarda una regla GLOBAL del usuario (preferencia, estrategia, anti-patron, flujo) que aplica a TODOS los proyectos")]
    fn global_guardar(&self, Parameters(a): Parameters<GlobalArgs>) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        let conf = a.confianza.unwrap_or(4).clamp(1, 5);
        db.execute(
            "INSERT INTO global_ctx(categoria, titulo, contenido, tags, confianza) VALUES(?1,?2,?3,?4,?5)
             ON CONFLICT(categoria, titulo) DO UPDATE SET
               contenido=excluded.contenido, tags=coalesce(excluded.tags, tags), confianza=excluded.confianza,
               creado=datetime('now')",
            params![a.categoria, a.titulo, a.contenido, a.tags, conf],
        ).map_err(|e| e.to_string())?;
        let id: i64 = db.query_row(
            "SELECT id FROM global_ctx WHERE categoria=?1 AND titulo=?2",
            params![a.categoria, a.titulo], |r| r.get(0)).map_err(|e| e.to_string())?;
        let contenido = format!("{} {} {} {}", a.categoria, a.titulo, a.contenido, a.tags.clone().unwrap_or_default());
        fts_sync(&db, "global", id, None, &contenido).map_err(|e| e.to_string())?;
        Ok(format!("global #{} guardado: [{}] {}", id, a.categoria, a.titulo))
    }

    #[tool(description = "Lista el contexto global del usuario (preferencias, estrategias, anti-patrones y flujos)")]
    fn global_listar(&self, Parameters(a): Parameters<GlobalListArgs>) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        let rows = query_lines(&db,
            "SELECT categoria, titulo, contenido, coalesce(tags,'') FROM global_ctx
             WHERE (?1 IS NULL OR categoria=?1) ORDER BY confianza DESC, creado DESC", &[&a.categoria],
            |r| Ok(format!("[{}] {}: {} ({})", r.get::<_,String>(0)?, r.get::<_,String>(1)?,
                r.get::<_,String>(2)?, r.get::<_,String>(3)?)));
        Ok(lines(rows, "sin contexto global guardado"))
    }

    #[tool(description = "Registra un cambio realizado en un proyecto (historial append-only, se consulta en el contexto)")]
    fn cambio_registrar(&self, Parameters(a): Parameters<CambioArgs>) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        let previo: Option<i64> = db.query_row(
            "SELECT id FROM cambios WHERE proyecto=?1 AND resumen=?2 AND date(creado)=date('now')",
            params![a.proyecto, a.resumen], |r| r.get(0)).optional().map_err(|e| e.to_string())?;
        let id = if let Some(id) = previo {
            db.execute("UPDATE cambios SET creado=datetime('now'), archivos=coalesce(?2,archivos), impacto=coalesce(?3,impacto) WHERE id=?1",
                params![id, a.archivos, a.impacto]).map_err(|e| e.to_string())?;
            id
        } else {
            db.execute("INSERT INTO cambios(proyecto, resumen, archivos, impacto) VALUES(?1,?2,?3,?4)",
                params![a.proyecto, a.resumen, a.archivos, a.impacto]).map_err(|e| e.to_string())?;
            db.last_insert_rowid()
        };
        let contenido = format!("{} {} {}", a.resumen, a.archivos.clone().unwrap_or_default(), a.impacto.clone().unwrap_or_default());
        fts_sync(&db, "cambio", id, Some(&a.proyecto), &contenido).map_err(|e| e.to_string())?;
        Ok(format!("cambio #{} {} en '{}'", id, if previo.is_some() { "ya estaba" } else { "registrado" }, a.proyecto))
    }

    #[tool(description = "Vincula un proyecto como parte de otro sistema (padre/hijo) para que el contexto traiga lo de ambos")]
    fn proyecto_vincular(&self, Parameters(a): Parameters<VincularArgs>) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        let n: i64 = db.query_row("SELECT count(*) FROM proyectos WHERE nombre=?1", params![a.hijo], |r| r.get(0)).map_err(|e| e.to_string())?;
        if n == 0 { return Err(format!("no existe el proyecto '{}'", a.hijo)); }
        db.execute("UPDATE proyectos SET proyecto_padre=?2, tipo=coalesce(?3, tipo), actualizado=datetime('now') WHERE nombre=?1",
            params![a.hijo, a.padre, a.tipo]).map_err(|e| e.to_string())?;
        Ok(format!("'{}' vinculado a '{}' ({})", a.hijo, a.padre, a.tipo.unwrap_or_else(|| "sin tipo".into())))
    }

    #[tool(description = "Borra un error registrado por sintoma y stack (util para limpiar pruebas)")]
    fn error_eliminar(&self, Parameters(a): Parameters<BorrarErrorArgs>) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        let stack = a.stack.clone().unwrap_or_else(|| "general".to_string());
        let id: Option<i64> = db.query_row(
            "SELECT id FROM errores WHERE sintoma=?1 AND stack=?2",
            params![a.sintoma, stack], |r| r.get(0)).optional().map_err(|e| e.to_string())?;
        match id {
            Some(id) => {
                db.execute("DELETE FROM memoria_fts WHERE tipo='error' AND ref_id=?1", params![id]).map_err(|e| e.to_string())?;
                db.execute("DELETE FROM errores WHERE id=?1", params![id]).map_err(|e| e.to_string())?;
                Ok(format!("error #{} eliminado", id))
            }
            None => Ok("no existia ese error".into()),
        }
    }

    #[tool(description = "Registra que skill se uso en un proyecto y si sirvio (util | parcial | inutil)")]
    fn skill_registrar(&self, Parameters(a): Parameters<SkillArgs>) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        let resultado = a.resultado.unwrap_or_else(|| "util".to_string());
        if !["util", "parcial", "inutil"].contains(&resultado.as_str()) {
            return Err("resultado debe ser util, parcial o inutil".into());
        }
        let previo: Option<i64> = db.query_row(
            "SELECT id FROM skills_usadas WHERE skill=?1 AND proyecto IS ?2 AND resultado=?3 AND nota IS ?4 AND date(creado)=date('now') ORDER BY id DESC LIMIT 1",
            params![a.skill, a.proyecto, resultado, a.nota], |r| r.get(0)).optional().map_err(|e| e.to_string())?;
        let id = if let Some(id) = previo {
            db.execute("UPDATE skills_usadas SET creado=datetime('now') WHERE id=?1", params![id]).map_err(|e| e.to_string())?;
            id
        } else {
            db.execute("INSERT INTO skills_usadas(skill, proyecto, resultado, nota) VALUES(?1,?2,?3,?4)",
                params![a.skill, a.proyecto, resultado, a.nota]).map_err(|e| e.to_string())?;
            db.last_insert_rowid()
        };
        let contenido = format!("{} {} {}", a.skill, resultado, a.nota.clone().unwrap_or_default());
        fts_sync(&db, "skill", id, a.proyecto.as_deref(), &contenido).map_err(|e| e.to_string())?;
        Ok(format!("skill '{}' {} como {}", a.skill, if previo.is_some() { "ya estaba" } else { "registrada" }, resultado))
    }

    #[tool(description = "Ranking de skills por efectividad: cuales conviene usar y cuales no")]
    fn skill_ranking(&self, Parameters(a): Parameters<RankingArgs>) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        let rows = query_lines(&db,
            "SELECT skill, count(*) usos,
                    sum(case when resultado='util' then 1 else 0 end) utiles,
                    sum(case when resultado='parcial' then 1 else 0 end) parciales,
                    sum(case when resultado='inutil' then 1 else 0 end) inutiles,
                    round(100.0*(sum(case when resultado='util' then 1 else 0 end) + 0.5*sum(case when resultado='parcial' then 1 else 0 end))/count(*),0) efectividad
             FROM skills_usadas
             WHERE (?1 IS NULL OR proyecto=?1)
             GROUP BY skill ORDER BY efectividad DESC, usos DESC", &[&a.proyecto],
            |r| Ok(format!("- {}: {}% en {} usos ({} util, {} parcial, {} inutil)",
                r.get::<_,String>(0)?, r.get::<_,f64>(5)?, r.get::<_,i64>(1)?,
                r.get::<_,i64>(2)?, r.get::<_,i64>(3)?, r.get::<_,i64>(4)?)));
        Ok(match rows {
            Ok(v) if v.is_empty() => "todavia no hay skills registradas".to_string(),
            Ok(v) => format!("Ranking de skills (mejor primero):\n{}", v.join("\n")),
            Err(e) => format!("error: {}", e),
        })
    }

    #[tool(description = "Busca en toda la memoria: proyectos, decisiones, lecciones, errores y skills")]
    fn memoria_buscar(&self, Parameters(a): Parameters<BuscarArgs>) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        let q = fts_query(&a.consulta);
        if q.is_empty() { return Ok("consulta vacia".into()); }
        let limite = a.limite.unwrap_or(10).clamp(1, 50);
        let rows = query_lines(&db,
            "SELECT tipo, ref_id, coalesce(proyecto,''), snippet(memoria_fts, 3, '[', ']', '...', 16)
             FROM memoria_fts
             WHERE memoria_fts MATCH ?1
               AND (?2 IS NULL OR tipo=?2)
               AND (?3 IS NULL OR proyecto=?3)
             ORDER BY bm25(memoria_fts) LIMIT ?4",
            &[&q, &a.tipo, &a.proyecto, &limite],
            |r| Ok(format!("[{} #{}] {}: {}", r.get::<_,String>(0)?, r.get::<_,i64>(1)?, r.get::<_,String>(2)?, r.get::<_,String>(3)?)));
        Ok(lines(rows, "sin coincidencias"))
    }

fn ficha_corta(db: &Connection, nombre: &str, cap: usize) -> Result<Vec<String>, String> {
    let head: Option<(Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>)> =
        db.query_row(
            "SELECT stack, resumen, repo, url_prod, url_dev, tipo, proyecto_padre FROM proyectos WHERE nombre=?1",
            params![nombre],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
        ).optional().map_err(|e| e.to_string())?;
    let (stack, resumen, repo, url_prod, url_dev, tipo, padre) = match head {
        Some(v) => v,
        None => return Ok(vec![format!("### {} (no registrado)", nombre)]),
    };
    let s = |v: Option<String>| v.unwrap_or_else(|| "-".into());
    let n = nombre.to_string();
    let l = cap.to_string();

    let mut out = vec![
        format!("### {} [{}]{}", nombre, s(tipo), padre.map(|p| format!(" (parte de {})", p)).unwrap_or_default()),
        format!("stack: {} | {}", s(stack), s(resumen)),
        format!("repo: {} | prod: {} | dev: {}", s(repo), s(url_prod), s(url_dev)),
    ];
    let eps = query_lines(db,
        "SELECT metodo, ruta, coalesce(descripcion,''), coalesce(auth,'-') FROM endpoints WHERE proyecto=?1 ORDER BY ruta LIMIT ?2",
        &[&n, &l],
        |r| Ok(format!("{} {} | {} | auth: {}", r.get::<_,String>(0)?, r.get::<_,String>(1)?, r.get::<_,String>(2)?, r.get::<_,String>(3)?)))?;
    out.push(format!("API: {}", lines(Ok(eps), "-")));
    let dep = query_lines(db,
        "SELECT plataforma, coalesce(dominio,'-'), coalesce(resultado,'-') FROM deploys WHERE proyecto=?1 ORDER BY creado DESC LIMIT 2",
        &[&n], |r| Ok(format!("{} {} ({})", r.get::<_,String>(0)?, r.get::<_,String>(1)?, r.get::<_,String>(2)?)))?;
    out.push(format!("Deploy: {}", lines(Ok(dep), "-")));
    let vars = query_lines(db,
        "SELECT nombre, CASE WHEN valor IS NULL OR valor='' THEN '(secreto)' ELSE valor END FROM variables_entorno WHERE proyecto=?1 ORDER BY nombre LIMIT 4",
        &[&n], |r| Ok(format!("{}={}", r.get::<_,String>(0)?, r.get::<_,String>(1)?)))?;
    out.push(format!("Variables: {}", lines(Ok(vars), "-")));
    let bld = query_lines(db,
        "SELECT comando FROM builds WHERE proyecto=?1 ORDER BY creado DESC LIMIT 2",
        &[&n], |r| r.get::<_,String>(0))?;
    out.push(format!("Build: {}", lines(Ok(bld), "-")));

    let decs = query_lines(db,
        "SELECT titulo, decision, coalesce(motivo,'-') FROM decisiones WHERE proyecto=?1 ORDER BY creado DESC LIMIT ?2",
        &[&n, &l],
        |r| Ok(format!("{}: {} (por que: {})", r.get::<_,String>(0)?, r.get::<_,String>(1)?, r.get::<_,String>(2)?)))?;
    out.push(format!("Decisiones: {}", lines(Ok(decs), "-")));

    let lecs = query_lines(db,
        "SELECT titulo, leccion, coalesce(tags,'') FROM lecciones WHERE proyecto=?1 ORDER BY confianza DESC, creado DESC LIMIT ?2",
        &[&n, &l],
        |r| Ok(format!("{}: {} [{}]", r.get::<_,String>(0)?, r.get::<_,String>(1)?, r.get::<_,String>(2)?)))?;
    out.push(format!("Lecciones: {}", lines(Ok(lecs), "-")));

    let errs = query_lines(db,
        "SELECT sintoma, coalesce(solucion,'sin fix'), ocurrencias, resuelto FROM errores WHERE proyecto=?1 ORDER BY resuelto, ocurrencias DESC LIMIT ?2",
        &[&n, &l],
        |r| Ok(format!("[{}] {} (x{}) => {}", if r.get::<_,i64>(3)? == 1 { "resuelto" } else { "abierto" },
            r.get::<_,String>(0)?, r.get::<_,i64>(2)?, r.get::<_,String>(1)?)))?;
    out.push(format!("Errores: {}", lines(Ok(errs), "-")));

    let cam = query_lines(db,
        "SELECT substr(resumen,1,160), coalesce(impacto,'') FROM cambios WHERE proyecto=?1 ORDER BY creado DESC, id DESC LIMIT ?2",
        &[&n, &l],
        |r| Ok(format!("{} {}", r.get::<_,String>(0)?, r.get::<_,String>(1)?)))?;
    out.push(format!("Cambios: {}", lines(Ok(cam), "-")));

    let sk = query_lines(db,
        "SELECT skill, coalesce(resultado,'-'), coalesce(nota,'') FROM skills_usadas WHERE proyecto=?1 ORDER BY creado DESC LIMIT ?2",
        &[&n, &l],
        |r| Ok(format!("{} [{}] {}", r.get::<_,String>(0)?, r.get::<_,String>(1)?, r.get::<_,String>(2)?)))?;
    out.push(format!("Skills: {}", lines(Ok(sk), "-")));
    Ok(out)
}

    #[tool(description = "Llena el contexto COMPLETO de un sistema en una sola llamada: cada parte (frontend/backend/desktop/scraper) con su repo, URLs, API, decisiones, lecciones, errores y skills. Si hay consulta, agrega coincidencias de todos los proyectos")]
    fn memoria_para_tarea(&self, Parameters(a): Parameters<TareaArgs>) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        let q = a.consulta.as_deref().map(fts_query).filter(|s| !s.is_empty());

        let raiz: Option<String> = if let Some(p) = &a.proyecto {
            let padre: Option<String> = db.query_row(
                "SELECT proyecto_padre FROM proyectos WHERE nombre=?1", params![p], |r| r.get(0)
            ).optional().map_err(|e| e.to_string())?.unwrap_or(None);
            Some(padre.unwrap_or_else(|| p.clone()))
        } else { None };

        out.push("## Contexto global del usuario".into());
        out.push(lines(query_lines(&db,
            "SELECT categoria, titulo, substr(contenido,1,180) FROM global_ctx ORDER BY confianza DESC, creado DESC LIMIT 8", &[],
            |r| Ok(format!("[{}] {}: {}", r.get::<_,String>(0)?, r.get::<_,String>(1)?, r.get::<_,String>(2)?))), "sin contexto global"));
        out.push(String::new());

        if let Some(r) = &raiz {
            let mut nombres = vec![r.clone()];
            let hijos = query_lines(&db,
                "SELECT nombre FROM proyectos WHERE proyecto_padre=?1 ORDER BY coalesce(tipo,''), nombre",
                &[r], |row| row.get::<_, String>(0))?;
            for h in hijos { if !nombres.contains(&h) { nombres.push(h); } }
            if nombres.len() > 1 {
                out.push(format!("## Sistema '{}' — {} partes (contexto completo)", r, nombres.len()));
            } else {
                out.push(format!("## Proyecto '{}' (contexto completo)", r));
            }
            for n in nombres.iter().take(8) {
                out.extend(Self::ficha_corta(&db, n, 5)?);
                out.push(String::new());
            }
        } else {
            out.push("## Memoria general".to_string());
        }

        let raiz_p = raiz.clone().unwrap_or_default();
        let stack_p = a.stack.clone().unwrap_or_default();
        out.push("## Errores abiertos del sistema".into());
        out.push(lines(query_lines(&db,
            "SELECT sintoma, coalesce(solucion,'sin fix'), ocurrencias, coalesce(proyecto,'-') FROM errores
             WHERE resuelto=0
               AND (?1 = '' OR proyecto=?1 OR proyecto IN (SELECT nombre FROM proyectos WHERE proyecto_padre=?1))
               AND (?2 = '' OR stack=?2)
             ORDER BY ocurrencias DESC LIMIT 5", &[&raiz_p, &stack_p],
            |r| Ok(format!("- x{} [{}] {} => {}", r.get::<_,i64>(2)?, r.get::<_,String>(3)?,
                r.get::<_,String>(0)?, r.get::<_,String>(1)?))), "ninguno"));

        if let Some(q) = &q {
            out.push(String::new()); out.push("## Coincidencias en otros proyectos".into());
            out.push(lines(query_lines(&db,
                "SELECT tipo, coalesce(proyecto,''), snippet(memoria_fts, 3, '[', ']', '...', 16)
                 FROM memoria_fts WHERE memoria_fts MATCH ?1 AND tipo IN ('leccion','decision','endpoint','cambio','global')
                 ORDER BY bm25(memoria_fts) LIMIT 5", &[q],
                |r| Ok(format!("- [{}] {}: {}", r.get::<_,String>(0)?, r.get::<_,String>(1)?, r.get::<_,String>(2)?))), "ninguna"));
        }

        out.push(String::new()); out.push("## Mejores skills".into());
        out.push(lines(query_lines(&db,
            "SELECT skill, round(100.0*(sum(case when resultado='util' then 1 else 0 end) + 0.5*sum(case when resultado='parcial' then 1 else 0 end))/count(*),0) ef, count(*) n
             FROM skills_usadas GROUP BY skill ORDER BY ef DESC, n DESC LIMIT 3", &[],
            |r| Ok(format!("- {} ({}% en {} usos)", r.get::<_,String>(0)?, r.get::<_,f64>(1)?, r.get::<_,i64>(2)?))), "sin datos"));
        Ok(out.join("\n"))
    }

    #[tool(description = "Borra una entrada por tipo e id (limpieza de pruebas o duplicados)")]
    fn memoria_eliminar(&self, Parameters(a): Parameters<EliminarArgs>) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        let tabla = match a.tipo.as_str() {
            "decision" => "decisiones", "leccion" => "lecciones", "error" => "errores",
            "cambio" => "cambios", "skill" => "skills_usadas", "endpoint" => "endpoints",
            "global" => "global_ctx", other => return Err(format!("tipo no valido: {}", other)),
        };
        db.execute(&format!("DELETE FROM memoria_fts WHERE tipo=?1 AND ref_id=?2"), params![a.tipo, a.id]).map_err(|e| e.to_string())?;
        let n = db.execute(&format!("DELETE FROM {} WHERE id=?1", tabla), params![a.id]).map_err(|e| e.to_string())?;
        Ok(if n == 0 { "no existia esa entrada".into() } else { format!("{} #{} eliminado", a.tipo, a.id) })
    }

    #[tool(description = "Registra un deploy: plataforma, que se desplego, dominio, comando y resultado")]
    fn deploy_registrar(&self, Parameters(a): Parameters<DeployArgs>) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        db.execute("INSERT INTO deploys(proyecto, plataforma, que, dominio, comando, resultado) VALUES(?1,?2,?3,?4,?5,?6)",
            params![a.proyecto, a.plataforma, a.que, a.dominio, a.comando, a.resultado]).map_err(|e| e.to_string())?;
        let id = db.last_insert_rowid();
        let contenido = format!("{} {} {} {}", a.plataforma, a.que, a.dominio.clone().unwrap_or_default(), a.resultado.clone().unwrap_or_default());
        fts_sync(&db, "deploy", id, Some(&a.proyecto), &contenido).map_err(|e| e.to_string())?;
        Ok(format!("deploy #{} registrado en '{}'", id, a.proyecto))
    }

    #[tool(description = "Lista los deploys registrados de un proyecto")]
    fn deploy_listar(&self, Parameters(a): Parameters<SoloProyectoArgs>) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        let rows = query_lines(&db,
            "SELECT plataforma, que, coalesce(dominio,'-'), coalesce(resultado,'-'), date(creado) FROM deploys WHERE proyecto=?1 ORDER BY creado DESC",
            &[&a.proyecto], |r| Ok(format!("- [{}] {} | {} | {} | {}",
                r.get::<_,String>(3)?, r.get::<_,String>(0)?, r.get::<_,String>(2)?, r.get::<_,String>(1)?, r.get::<_,String>(4)?)))?;
        Ok(lines(Ok(rows), "sin deploys registrados"))
    }

    #[tool(description = "Registra una variable de entorno. NUNCA guardar valores de tokens/secrets: solo nombre y proposito")]
    fn variable_registrar(&self, Parameters(a): Parameters<VariableArgs>) -> Result<String, String> {
        let secreto = ["TOKEN","SECRET","PASSWORD","PASS","KEY","CREDENTIAL","APIKEY"].iter().any(|k| a.nombre.to_uppercase().contains(k));
        let valor = if secreto { None } else { a.valor.filter(|v| !v.is_empty()) };
        let db = self.db.lock().map_err(|e| e.to_string())?;
        db.execute(
            "INSERT INTO variables_entorno(proyecto, nombre, valor, proposito) VALUES(?1,?2,?3,?4)
             ON CONFLICT(proyecto, nombre) DO UPDATE SET
               valor=coalesce(excluded.valor, valor), proposito=coalesce(excluded.proposito, proposito)",
            params![a.proyecto, a.nombre, valor, a.proposito]).map_err(|e| e.to_string())?;
        let id: i64 = db.query_row("SELECT id FROM variables_entorno WHERE proyecto=?1 AND nombre=?2",
            params![a.proyecto, a.nombre], |r| r.get(0)).map_err(|e| e.to_string())?;
        let contenido = format!("{} {} {}", a.nombre, valor.clone().unwrap_or_default(), a.proposito.clone().unwrap_or_default());
        fts_sync(&db, "variable", id, Some(&a.proyecto), &contenido).map_err(|e| e.to_string())?;
        Ok(format!("variable '{}' {} en '{}'{}", a.nombre, if secreto { "registrada sin valor (secreta)" } else { "registrada" }, a.proyecto,
            if secreto { "" } else { "" }))
    }

    #[tool(description = "Lista las variables de entorno (nombres, valores no secretos y proposito)")]
    fn variable_listar(&self, Parameters(a): Parameters<SoloProyectoArgs>) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        let rows = query_lines(&db,
            "SELECT nombre, CASE WHEN valor IS NULL OR valor='' THEN '(secreto o sin valor)' ELSE valor END, coalesce(proposito,'-') FROM variables_entorno WHERE proyecto=?1 ORDER BY nombre",
            &[&a.proyecto], |r| Ok(format!("- {}={} | {}", r.get::<_,String>(0)?, r.get::<_,String>(1)?, r.get::<_,String>(2)?)))?;
        Ok(lines(Ok(rows), "sin variables registradas"))
    }

    #[tool(description = "Registra el comando de build o arranque de un proyecto")]
    fn build_registrar(&self, Parameters(a): Parameters<BuildArgs>) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        db.execute("INSERT INTO builds(proyecto, comando, proposito) VALUES(?1,?2,?3)",
            params![a.proyecto, a.comando, a.proposito]).map_err(|e| e.to_string())?;
        let id = db.last_insert_rowid();
        let contenido = format!("{} {}", a.comando, a.proposito.clone().unwrap_or_default());
        fts_sync(&db, "build", id, Some(&a.proyecto), &contenido).map_err(|e| e.to_string())?;
        Ok(format!("build #{} registrado en '{}'", id, a.proyecto))
    }

    #[tool(description = "Lista los comandos de build de un proyecto")]
    fn build_listar(&self, Parameters(a): Parameters<SoloProyectoArgs>) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        let rows = query_lines(&db,
            "SELECT comando, coalesce(proposito,'-') FROM builds WHERE proyecto=?1 ORDER BY creado DESC",
            &[&a.proyecto], |r| Ok(format!("- {} | {}", r.get::<_,String>(0)?, r.get::<_,String>(1)?)))?;
        Ok(lines(Ok(rows), "sin builds registrados"))
    }

    #[tool(description = "Audita si un proyecto tiene TODO guardado: repo, URLs, stack, brief, API, variables, builds, deploys, decisiones, lecciones y cambios. Un padre suma lo de sus partes. Devuelve checklist y % de completitud")]
    fn proyecto_auditar(&self, Parameters(a): Parameters<AuditarArgs>) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        let p = a.proyecto.clone();
        let base: Option<(Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>)> =
            db.query_row("SELECT ruta, stack, resumen, repo, url_prod, url_dev, url_docs, brief, tipo FROM proyectos WHERE nombre=?1",
                params![p], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?)))
                .optional().map_err(|e| e.to_string())?;
        let (ruta, stack, resumen, repo, prod, dev, docs, brief, tipo) = match base {
            Some(v) => v,
            None => return Err(format!("proyecto '{}' no existe", a.proyecto)),
        };
        let hijos: i64 = db.query_row("SELECT count(*) FROM proyectos WHERE proyecto_padre=?1", params![p], |r| r.get(0)).unwrap_or(0);
        // Una parte no tiene hijos: cuenta solo lo suyo. Un padre suma lo de sus partes.
        let conteo = |tabla: &str| -> i64 {
            db.query_row(
                &format!("SELECT count(*) FROM {} WHERE proyecto=?1 OR proyecto IN (SELECT nombre FROM proyectos WHERE proyecto_padre=?1)", tabla),
                params![p], |r| r.get(0)).unwrap_or(0)
        };
        let hijo_tiene = |col: &str| -> bool {
            db.query_row(
                &format!("SELECT count(*) FROM proyectos WHERE proyecto_padre=?1 AND {} IS NOT NULL AND {} != ''", col, col),
                params![p], |r| r.get::<_, i64>(0)).unwrap_or(0) > 0
        };
        let hijos_no_playbook: i64 = db.query_row(
            "SELECT count(*) FROM proyectos WHERE proyecto_padre=?1 AND coalesce(tipo,'') != 'playbook'",
            params![p], |r| r.get(0)).unwrap_or(0);
        // Un recetario (playbook) no tiene codigo: no se le exigen repo/URL/API/vars/builds/deploys.
        let es_docs = tipo.as_deref() == Some("playbook") || (hijos > 0 && hijos_no_playbook == 0);
        let llena = |v: &Option<String>| v.as_deref().map(|x| !x.trim().is_empty()).unwrap_or(false);
        let es_servicio = matches!(tipo.as_deref(), Some("backend") | Some("desktop") | Some("servicio"));
        let checks: Vec<(&str, bool, bool)> = vec![
            ("ruta", llena(&ruta), !es_docs),
            ("stack", llena(&stack), true),
            ("resumen", llena(&resumen), true),
            ("repo", llena(&repo) || hijo_tiene("repo"), !es_docs),
            ("url_prod", llena(&prod) || hijo_tiene("url_prod"), !es_docs && !es_servicio),
            ("url_dev o url_docs", llena(&dev) || llena(&docs) || hijo_tiene("url_dev") || hijo_tiene("url_docs"), false),
            ("brief (ESTADO/DECISIONES/REGLAS)", llena(&brief), true),
            ("partes vinculadas", hijos > 0, false),
            ("endpoints/API", conteo("endpoints") > 0, !es_docs),
            ("variables de entorno", conteo("variables_entorno") > 0, !es_docs),
            ("builds", conteo("builds") > 0, !es_docs),
            ("deploys", conteo("deploys") > 0, !es_docs),
            ("decisiones", conteo("decisiones") > 0, !es_docs),
            ("lecciones", conteo("lecciones") > 0, true),
            ("cambios", conteo("cambios") > 0, !es_docs),
            ("errores registrados", conteo("errores") > 0, false),
            ("skills usadas", conteo("skills_usadas") > 0, false),
        ];
        let obligatorios: Vec<&(&str, bool, bool)> = checks.iter().filter(|x| x.2).collect();
        let ok = obligatorios.iter().filter(|x| x.1).count();
        let total = obligatorios.len();
        let pct = if total == 0 { 100 } else { ok * 100 / total };
        let mut out = vec![format!("# auditoria de '{}' => {}% ({}/{})", a.proyecto, pct, ok, total)];
        for (nombre, estado, oblig) in &checks {
            let marca = if *estado { "OK " } else if *oblig { "FALTA" } else { "opcional" };
            out.push(format!("- [{}] {}", marca, nombre));
        }
        let faltan: Vec<&str> = checks.iter().filter(|x| !x.1 && x.2).map(|x| x.0).collect();
        if !faltan.is_empty() {
            out.push(String::new());
            out.push(format!("Para completar: {}", faltan.join(", ")));
        }
        Ok(out.join("\n"))
    }

    #[tool(description = "Guarda o actualiza el resumen compacto (brief) de un proyecto; se muestra primero en memoria_brief")]
    fn contexto_actualizar(&self, Parameters(a): Parameters<BriefArgs>) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        let texto = a.texto.clone().unwrap_or_default();
        if texto.is_empty() { return Err("texto vacio".into()); }
        db.execute("UPDATE proyectos SET brief=?2, actualizado=datetime('now') WHERE nombre=?1",
            params![a.proyecto, texto]).map_err(|e| e.to_string())?;
        Ok(format!("brief actualizado de '{}'", a.proyecto))
    }

    #[tool(description = "Resumen compacto (brief) de un proyecto o de todo un sistema: lo esencial en pocas lineas")]
    fn memoria_brief(&self, Parameters(a): Parameters<BriefArgs>) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        let mut nombres = vec![a.proyecto.clone()];
        let hijos = query_lines(&db,
            "SELECT nombre FROM proyectos WHERE proyecto_padre=?1 ORDER BY coalesce(tipo,''), nombre",
            &[&a.proyecto], |r| r.get::<_, String>(0))?;
        for h in hijos { if !nombres.contains(&h) { nombres.push(h); } }
        let mut out = Vec::new();
        for nombre in nombres.iter().take(8) {
            let head: Option<(Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>)> = db.query_row(
                "SELECT stack, resumen, repo, url_prod, url_dev, brief FROM proyectos WHERE nombre=?1",
                params![nombre],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))).optional().map_err(|e| e.to_string())?;
            let (stack, resumen, repo, prod, dev, brief) = match head {
                Some(v) => v,
                None => { out.push(format!("### {} (no registrado)", nombre)); continue; }
            };
            let sv = |v: Option<String>| v.unwrap_or_else(|| "-".into());
            out.push(format!("### {} [{}]", nombre, sv(stack)));
            if let Some(b) = brief.filter(|b| !b.trim().is_empty()) {
                out.push(format!("RESUMEN: {}", b));
            }
            out.push(format!("{}", sv(resumen)));
            out.push(format!("repo: {} | prod: {} | dev: {}", sv(repo), sv(prod), sv(dev)));
            let ep = query_lines(&db, "SELECT metodo, ruta FROM endpoints WHERE proyecto=?1 ORDER BY ruta LIMIT 6",
                &[nombre], |r| Ok(format!("{} {}", r.get::<_,String>(0)?, r.get::<_,String>(1)?)))?;
            out.push(format!("API: {}", lines(Ok(ep), "-")));
            let dec = query_lines(&db, "SELECT titulo FROM decisiones WHERE proyecto=?1 ORDER BY creado DESC LIMIT 3",
                &[nombre], |r| r.get::<_,String>(0))?;
            out.push(format!("Decisiones: {}", lines(Ok(dec), "-")));
            let err = query_lines(&db, "SELECT sintoma FROM errores WHERE proyecto=?1 AND resuelto=0 ORDER BY ocurrencias DESC LIMIT 3",
                &[nombre], |r| r.get::<_,String>(0))?;
            out.push(format!("Errores abiertos: {}", lines(Ok(err), "ninguno")));
            let lec = query_lines(&db, "SELECT titulo FROM lecciones WHERE proyecto=?1 ORDER BY confianza DESC, creado DESC LIMIT 3",
                &[nombre], |r| r.get::<_,String>(0))?;
            out.push(format!("Lecciones: {}", lines(Ok(lec), "-")));
            let sk = query_lines(&db, "SELECT skill FROM skills_usadas WHERE proyecto=?1 GROUP BY skill ORDER BY count(*) DESC LIMIT 2",
                &[nombre], |r| r.get::<_,String>(0))?;
            out.push(format!("Skills: {}", lines(Ok(sk), "-")));
            let cam = query_lines(&db, "SELECT substr(resumen,1,90) FROM cambios WHERE proyecto=?1 ORDER BY creado DESC, id DESC LIMIT 2",
                &[nombre], |r| r.get::<_,String>(0))?;
            out.push(format!("Cambios: {}", lines(Ok(cam), "-")));
            out.push(String::new());
        }
        Ok(out.join("\n").trim().to_string())
    }

    #[tool(description = "Backup exacto de toda la memoria: devuelve la base SQLite completa en base64 (JSON con ruta, bytes y base64)")]
    fn memoria_backup(&self) -> Result<String, String> {
        {
            let db = self.db.lock().map_err(|e| e.to_string())?;
            db.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").map_err(|e| e.to_string())?;
        }
        let ruta = db_path();
        let bytes = std::fs::read(&ruta).map_err(|e| format!("no se pudo leer {}: {}", ruta, e))?;
        use base64::Engine;
        let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
        Ok(serde_json::json!({ "ruta": ruta, "bytes": bytes.len(), "base64": b64 }).to_string())
    }

    #[tool(description = "Restaura la memoria completa desde el base64 de memoria_backup (reemplaza la base actual)")]
    fn memoria_restaurar(&self, Parameters(a): Parameters<RestaurarArgs>) -> Result<String, String> {
        use base64::Engine;
        let bytes = base64::engine::general_purpose::STANDARD.decode(a.datos.trim()).map_err(|e| format!("base64 invalido: {}", e))?;
        if bytes.len() < 16 || &bytes[..16] != b"SQLite format 3\0" {
            return Err("no parece una base SQLite valida".into());
        }
        let ruta = db_path();
        let tmp = format!("{}.restore", ruta);
        std::fs::write(&tmp, &bytes).map_err(|e| format!("no se pudo escribir {}: {}", tmp, e))?;
        let mut g = self.db.lock().map_err(|e| e.to_string())?;
        let vieja = std::mem::replace(&mut *g, Connection::open_in_memory().map_err(|e| e.to_string())?);
        drop(vieja);
        std::fs::rename(&tmp, &ruta).map_err(|e| format!("no se pudo reemplazar {}: {}", ruta, e))?;
        *g = Connection::open(&ruta).map_err(|e| e.to_string())?;
        g.execute_batch("PRAGMA journal_mode=WAL; PRAGMA busy_timeout=5000;").map_err(|e| e.to_string())?;
        Ok(format!("memoria restaurada en {} ({} bytes)", ruta, bytes.len()))
    }

    #[tool(description = "Sube (crea o actualiza) una skill al servidor: SKILL.md y sus archivos de referencia, y recarga el catalogo")]
    fn skill_subir(&self, Parameters(a): Parameters<SkillSubirArgs>) -> Result<String, String> {
        if !a.nombre.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_' || c == '.') || a.nombre.contains("..") {
            return Err("nombre de skill invalido".into());
        }
        if !a.archivos.iter().any(|x| x.ruta == "SKILL.md") {
            return Err("falta SKILL.md".into());
        }
        let root = skills_dir().join(&a.nombre);
        for archivo in &a.archivos {
            let rel = Path::new(&archivo.ruta);
            if rel.is_absolute() || rel.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
                return Err(format!("ruta invalida: {}", archivo.ruta));
            }
            let destino = root.join(rel);
            if let Some(padre) = destino.parent() {
                std::fs::create_dir_all(padre).map_err(|e| e.to_string())?;
            }
            std::fs::write(&destino, &archivo.contenido).map_err(|e| e.to_string())?;
        }
        self.skills.reload().map_err(|e| format!("{:?}", e))?;
        Ok(format!("skill '{}' subida ({} archivos)", a.nombre, a.archivos.len()))
    }

    #[tool(description = "Recarga el catalogo de skills desde el disco (despues de agregar o editar SKILL.md)")]
    fn skills_recargar(&self) -> Result<String, String> {
        self.skills.reload().map_err(|e| format!("{:?}", e))?;
        let lista = self.skills.list_skills();
        Ok(format!("skills recargadas: {} ({} recursos)", lista.skills.len(), self.skills.resources().len()))
    }

    #[tool(description = "Elimina duplicados exactos (misma clave natural) dejando la entrada mas antigua; idempotente")]
    fn memoria_dedupe(&self) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        let mut borrados: Vec<String> = Vec::new();
        let mut limpiar = |tipo: &str, tabla: &str, clave: &str, cols: &str, keyfn: fn(&rusqlite::Row) -> rusqlite::Result<String>| -> Result<(), String> {
            let sql = format!("SELECT id, {} FROM {}", cols, tabla);
            let mut st = db.prepare(&sql).map_err(|e| e.to_string())?;
            let it = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, keyfn(r)?))).map_err(|e| e.to_string())?;
            let mut vistos: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
            let mut duplicados: Vec<i64> = Vec::new();
            for row in it {
                let (id, k) = row.map_err(|e| e.to_string())?;
                if vistos.insert(k.clone(), id).is_some() { duplicados.push(id); }
            }
            for id in duplicados {
                db.execute(&format!("DELETE FROM memoria_fts WHERE tipo=?1 AND ref_id=?2"), params![tipo, id]).ok();
                db.execute(&format!("DELETE FROM {} WHERE id=?1", tabla), params![id]).map_err(|e| e.to_string())?;
                borrados.push(format!("{} #{}", tipo, id));
            }
            let _ = clave;
            Ok(())
        };
        limpiar("decision", "decisiones", "proyecto+titulo", "coalesce(proyecto,''), titulo", |r| Ok(format!("{}|{}", r.get::<_,String>(1)?, r.get::<_,String>(2)?)))?;
        limpiar("leccion", "lecciones", "proyecto+titulo", "coalesce(proyecto,''), titulo", |r| Ok(format!("{}|{}", r.get::<_,String>(1)?, r.get::<_,String>(2)?)))?;
        limpiar("error", "errores", "sintoma+stack", "sintoma, coalesce(stack,'')", |r| Ok(format!("{}|{}", r.get::<_,String>(1)?, r.get::<_,String>(2)?)))?;
        limpiar("skill", "skills_usadas", "skill+proyecto+resultado+nota", "skill, coalesce(proyecto,''), coalesce(resultado,''), coalesce(nota,'')", |r| Ok(format!("{}|{}|{}|{}", r.get::<_,String>(1)?, r.get::<_,String>(2)?, r.get::<_,String>(3)?, r.get::<_,String>(4)?)))?;
        limpiar("cambio", "cambios", "proyecto+resumen+dia", "proyecto, resumen, date(creado)", |r| Ok(format!("{}|{}|{}", r.get::<_,String>(1)?, r.get::<_,String>(2)?, r.get::<_,String>(3)?)))?;
        limpiar("endpoint", "endpoints", "proyecto+metodo+ruta", "proyecto, metodo, ruta", |r| Ok(format!("{}|{}|{}", r.get::<_,String>(1)?, r.get::<_,String>(2)?, r.get::<_,String>(3)?)))?;
        Ok(if borrados.is_empty() { "sin duplicados".into() } else { format!("eliminados {}: {}", borrados.len(), borrados.join(", ")) })
    }

    #[tool(description = "Estadisticas globales: totales, errores que mas se repiten y proyectos activos")]
    fn memoria_stats(&self) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for (tabla, etiqueta) in [("global_ctx","global"),("proyectos","proyectos"),("decisiones","decisiones"),("lecciones","lecciones"),("errores","errores"),("cambios","cambios"),("skills_usadas","skills")] {
            let n: i64 = db.query_row(&format!("SELECT count(*) FROM {}", tabla), [], |r| r.get(0)).map_err(|e| e.to_string())?;
            out.push(format!("{}: {}", etiqueta, n));
        }
        let abiertos: i64 = db.query_row("SELECT count(*) FROM errores WHERE resuelto=0", [], |r| r.get(0)).map_err(|e| e.to_string())?;
        out.push(format!("errores abiertos: {}", abiertos));
        out.push(String::new()); out.push("Errores recurrentes:".into());
        let rows = query_lines(&db,
            "SELECT sintoma, ocurrencias, coalesce(solucion,'-'), resuelto FROM errores ORDER BY ocurrencias DESC LIMIT 5", &[],
            |r| Ok(format!("- x{} {} => {} [{}]", r.get::<_,i64>(1)?, r.get::<_,String>(0)?, r.get::<_,String>(2)?,
                if r.get::<_,i64>(3)? == 1 { "resuelto" } else { "abierto" })));
        out.push(lines(rows, "ninguno"));
        Ok(out.join("\n"))
    }

    #[tool(description = "Registra o actualiza un endpoint de la API: metodo, ruta, request y response de ejemplo")]
    fn endpoint_registrar(&self, Parameters(a): Parameters<EndpointArgs>) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        let metodo = a.metodo.unwrap_or_else(|| "GET".into()).to_uppercase();
        db.execute(
            "INSERT INTO endpoints(proyecto, nombre, metodo, ruta, descripcion, request, response, auth)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8)
             ON CONFLICT(proyecto, metodo, ruta) DO UPDATE SET
               nombre=excluded.nombre,
               descripcion=coalesce(excluded.descripcion, descripcion),
               request=coalesce(excluded.request, request),
               response=coalesce(excluded.response, response),
               auth=coalesce(excluded.auth, auth),
               actualizado=datetime('now')",
            params![a.proyecto, a.nombre, metodo, a.ruta, a.descripcion, a.request, a.response, a.auth],
        ).map_err(|e| e.to_string())?;
        let id: i64 = db.query_row(
            "SELECT id FROM endpoints WHERE proyecto=?1 AND metodo=?2 AND ruta=?3",
            params![a.proyecto, metodo, a.ruta], |r| r.get(0)).map_err(|e| e.to_string())?;
        let base: Option<String> = db.query_row(
            "SELECT coalesce(url_prod, url_dev) FROM proyectos WHERE nombre=?1",
            params![a.proyecto], |r| r.get(0)).unwrap_or(None);
        let full = if a.ruta.starts_with("http") {
            a.ruta.clone()
        } else {
            format!("{}{}", base.unwrap_or_default(), a.ruta)
        };
        let contenido = format!("{} {} {} {} {}", a.nombre, metodo, a.ruta, a.descripcion.clone().unwrap_or_default(), a.response.clone().unwrap_or_default());
        fts_sync(&db, "endpoint", id, Some(&a.proyecto), &contenido).map_err(|e| e.to_string())?;
        db.execute("UPDATE proyectos SET actualizado=datetime('now') WHERE nombre=?1", params![a.proyecto]).ok();
        Ok(format!("endpoint #{} guardado: {} {}", id, metodo, full))
    }

    #[tool(description = "Lista los endpoints de un proyecto con su URL completa, auth y descripcion")]
    fn endpoint_listar(&self, Parameters(a): Parameters<EndpointsArgs>) -> Result<String, String> {
        let db = self.db.lock().map_err(|e| e.to_string())?;
        let filtro = a.filtro.map(|f| format!("%{}%", f));
        let rows = query_lines(&db,
            "SELECT e.metodo, e.ruta, e.nombre, coalesce(e.descripcion,''), coalesce(e.auth,'-'),
                    coalesce(p.url_prod, p.url_dev, '')
             FROM endpoints e LEFT JOIN proyectos p ON p.nombre=e.proyecto
             WHERE e.proyecto=?1
               AND (?2 IS NULL OR e.ruta LIKE ?2 OR e.nombre LIKE ?2 OR e.metodo LIKE ?2)
             ORDER BY e.ruta", &[&a.proyecto, &filtro],
            |r| {
                let ruta: String = r.get(1)?;
                let base: String = r.get(5)?;
                let full = if ruta.starts_with("http") { ruta.clone() } else { format!("{}{}", base, ruta) };
                Ok(format!("- {} {} = {} | {} | auth: {}", r.get::<_,String>(0)?, full, r.get::<_,String>(2)?, r.get::<_,String>(3)?, r.get::<_,String>(4)?))
            });
        Ok(lines(rows, "sin endpoints registrados para ese proyecto"))
    }


    #[tool(description = "Busqueda semantica: encuentra por significado usando embeddings (si estan configurados) o expansion de sinonimos + similitud offline. Devuelve pocas lineas para ahorrar tokens")]
    async fn memoria_buscar_semantica(&self, Parameters(a): Parameters<SemanticaArgs>) -> Result<String, String> {
        let limite = a.limite.unwrap_or(5).clamp(1, 10) as usize;
        let mut filas: Vec<(String, i64, String, String)> = Vec::new();
        {
            let db = self.db.lock().map_err(|e| e.to_string())?;
            let mut st = db.prepare("SELECT tipo, ref_id, coalesce(proyecto,''), contenido FROM memoria_fts LIMIT 500")
                .map_err(|e| e.to_string())?;
            let it = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
                .map_err(|e| e.to_string())?;
            for row in it { filas.push(row.map_err(|e| e.to_string())?); }
        }
        if filas.is_empty() { return Ok("sin memorias guardadas".into()); }

        let base_url = std::env::var("EMBEDDING_BASE_URL").ok();
        let api_key = std::env::var("EMBEDDING_API_KEY").ok();
        let mut scored: Vec<(f64, String, i64, String, String)> = Vec::new();

        if let (Some(base), Some(key)) = (base_url, api_key) {
            let cliente = reqwest::Client::new();
            let mut textos = vec![a.consulta.clone()];
            textos.extend(filas.iter().map(|f| f.3.clone()));
            let modelo = std::env::var("EMBEDDING_MODEL").unwrap_or_else(|_| "text-embedding-3-small".into());
            let resp = cliente
                .post(format!("{}/embeddings", base.trim_end_matches('/')))
                .bearer_auth(key)
                .json(&serde_json::json!({ "model": modelo, "input": textos }))
                .send().await.map_err(|e| format!("embeddings: {}", e))?;
            let json: serde_json::Value = resp.json().await.map_err(|e| format!("embeddings json: {}", e))?;
            let datos = json.get("data").and_then(|d| d.as_array())
                .ok_or_else(|| "respuesta de embeddings sin data".to_string())?;
            let vecs: Vec<Vec<f64>> = datos.iter().filter_map(|d| d.get("embedding").and_then(|e| e.as_array())
                .map(|arr| arr.iter().filter_map(|v| v.as_f64()).collect())).collect();
            if vecs.len() == filas.len() + 1 {
                let qv = &vecs[0];
                for (i, f) in filas.iter().enumerate() {
                    scored.push((coseno(qv, &vecs[i+1]), f.0.clone(), f.1, f.2.clone(), f.3.clone()));
                }
            }
        }
        if scored.is_empty() {
            let qn = norm(&expandir(&norm(&a.consulta)).join(" "));
            for f in &filas {
                let score = similitud(&qn, &norm(&f.3));
                scored.push((score, f.0.clone(), f.1, f.2.clone(), f.3.clone()));
            }
        }
        scored.sort_by(|x, y| y.0.partial_cmp(&x.0).unwrap_or(std::cmp::Ordering::Equal));
        let out: Vec<String> = scored.into_iter().take(limite).filter(|x| x.0 > 0.0).map(|x| {
            let texto = x.4.chars().take(140).collect::<String>();
            format!("[{:.2}] {} #{} {}: {}", x.0, x.1, x.2, if x.3.is_empty() { "general" } else { &x.3 }, texto)
        }).collect();
        Ok(lines(Ok(out), "sin coincidencias semanticas"))
    }

    #[tool(description = "Importa un proyecto desde una carpeta: detecta stack por manifiestos y lo registra si no existe")]
    fn proyecto_importar(&self, Parameters(a): Parameters<ImportarArgs>) -> Result<String, String> {
        let dir = Path::new(&a.ruta);
        if !dir.is_dir() { return Err(format!("no es una carpeta: {}", a.ruta)); }
        let nombre = dir.file_name().and_then(|s| s.to_str()).unwrap_or("proyecto").to_string();
        let mut stack: Vec<String> = Vec::new();

        // Escanea el root y un nivel de subcarpetas (monorepos: frontend/backend/mobile)
        let mut dirs: Vec<std::path::PathBuf> = vec![dir.to_path_buf()];
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    let n = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
                    if !["node_modules", ".git", "target", "dist", "build", ".next", "vendor", ".venv", "__pycache__"].contains(&n.as_str()) {
                        dirs.push(p);
                    }
                }
            }
        }
        let has = |f: &str| dirs.iter().any(|d| d.join(f).exists());
        let first_file = |f: &str| dirs.iter().find_map(|d| std::fs::read_to_string(d.join(f)).ok());

        if has("package.json") {
            stack.push("Node".into());
            let raw = dirs.iter().filter_map(|d| std::fs::read_to_string(d.join("package.json")).ok()).collect::<Vec<_>>().join("\n").to_lowercase();
            for (k, v) in [("\"next\"","Next.js"),("\"react\"","React"),("\"vue\"","Vue"),("\"svelte\"","Svelte"),("express","Express"),("electron","Electron"),("expo","Expo"),("nestjs","NestJS"),("prisma","Prisma"),("mongoose","MongoDB"),("pg\"","Postgres")] {
                if raw.contains(k) { stack.push(v.into()); }
            }
        }
        if has("angular.json") { stack.push("Angular".into()); }
        if has("Cargo.toml") { stack.push("Rust".into()); }
        if has("go.mod") { stack.push("Go".into()); }
        if has("pyproject.toml") || has("requirements.txt") { stack.push("Python".into()); }
        if has("composer.json") { stack.push("PHP".into()); }
        if has("pubspec.yaml") { stack.push("Flutter".into()); }
        if has("Dockerfile") || has("docker-compose.yml") { stack.push("Docker".into()); }
        if dirs.iter().any(|d| std::fs::read_dir(d).ok().map(|it| it.filter_map(|e| e.ok()).any(|e| { let n = e.file_name().to_string_lossy().to_lowercase(); n.ends_with(".csproj") || n.ends_with(".sln") })).unwrap_or(false)) {
            stack.push(".NET".into());
        }
        stack.sort(); stack.dedup();
        let _ = &first_file;
        if stack.is_empty() { stack.push("desconocido".into()); }
        let stack = stack.join(" + ");
        let repo = std::fs::read_to_string(dir.join(".git").join("config")).ok()
            .and_then(|c| c.lines().find(|l| l.contains("url =")).map(|l| l.split("url =").nth(1).unwrap_or("").trim().to_string()));

        let db = self.db.lock().map_err(|e| e.to_string())?;
        let existe: i64 = db.query_row("SELECT count(*) FROM proyectos WHERE nombre=?1", params![nombre], |r| r.get(0)).map_err(|e| e.to_string())?;
        if existe > 0 { return Ok(format!("'{}' ya estaba registrado (sin cambios)", nombre)); }
        db.execute("INSERT INTO proyectos(nombre, ruta, stack, resumen, repo) VALUES(?1,?2,?3,'importado, completar resumen',?4)",
            params![nombre, a.ruta, stack, repo]).map_err(|e| e.to_string())?;
        let id = db.last_insert_rowid();
        fts_sync(&db, "proyecto", id, Some(&nombre), &format!("{} {}", nombre, stack)).map_err(|e| e.to_string())?;
        Ok(format!("importado: {} [{}]", nombre, stack))
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for Memoria {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(
            ServerCapabilities::builder().enable_tools().enable_resources().enable_skills_with_directory_read().build(),
        )
        .with_server_info(Implementation::from_build_env())
        .with_instructions(
            "Memoria de proyectos jorgito. Tools para guardar/consultar; resources jorgito://proyecto/<nombre> con la ficha completa."
                .to_string(),
        )
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        _ctx: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, McpError> {
        let db = self.db.lock().map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let mut filas: Vec<(String, String, String, String)> = Vec::new();
        {
            let mut st = db.prepare(
                "SELECT nombre, coalesce(resumen,''), coalesce(tipo,''), coalesce(proyecto_padre,'') FROM proyectos ORDER BY nombre",
            ).map_err(|e| McpError::internal_error(e.to_string(), None))?;
            let it = st.query_map([], |r| {
                Ok((r.get::<_,String>(0)?, r.get::<_,String>(1)?, r.get::<_,String>(2)?, r.get::<_,String>(3)?))
            }).map_err(|e| McpError::internal_error(e.to_string(), None))?;
            for row in it {
                filas.push(row.map_err(|e| McpError::internal_error(e.to_string(), None))?);
            }
        }
        let mut resources: Vec<Resource> = filas.into_iter().map(|(n, res, tipo, padre)| {
            let mut r = Resource::new(format!("jorgito://proyecto/{}", uri_encode(&n)), n.clone());
            r.description = Some(if tipo.is_empty() {
                format!("{}: {}", n, res)
            } else {
                format!("{} [{}] (parte de {}): {}", n, tipo, padre, res)
            });
            r.mime_type = Some("text/markdown".into());
            r
        }).collect();
        resources.extend(self.skills.resources());
        Ok(ListResourcesResult { resources, ..Default::default() })
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _ctx: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, McpError> {
        let uri = request.uri.clone();
        if let Some(r) = self.skills.read_resource(&uri) {
            return Ok(r.into());
        }
        let nombre = uri_decode(uri.strip_prefix("jorgito://proyecto/").unwrap_or(""));
        let db = self.db.lock().map_err(|e| McpError::internal_error(e.to_string(), None))?;
        match Self::ficha_texto(&db, &nombre) {
            Ok(mut texto) => {
                if let Ok(hijos) = query_lines(&db,
                    "SELECT nombre FROM proyectos WHERE proyecto_padre=?1 ORDER BY coalesce(tipo,''), nombre",
                    &[&nombre], |r| r.get::<_, String>(0))
                {
                    for h in hijos {
                        if let Ok(hf) = Self::ficha_texto(&db, &h) {
                            texto.push_str("\n\n---\n\n");
                            texto.push_str(&hf);
                        }
                    }
                }
                Ok(ReadResourceResult::new(vec![ResourceContents::text(texto, uri)]).into())
            }
            Err(_) => Err(McpError::resource_not_found("resource_not_found", None)),
        }
    }

    async fn list_skills(
        &self,
        _request: Option<PaginatedRequestParams>,
        _ctx: RequestContext<RoleServer>,
    ) -> Result<ListSkillsResult, McpError> {
        Ok(self.skills.list_skills())
    }

    async fn get_skill(
        &self,
        request: GetSkillRequestParams,
        _ctx: RequestContext<RoleServer>,
    ) -> Result<GetSkillResult, McpError> {
        self.skills.get_skill(&request.uri)
    }

    async fn read_resource_directory(
        &self,
        request: ReadResourceDirectoryRequestParams,
        _ctx: RequestContext<RoleServer>,
    ) -> Result<ReadResourceDirectoryResult, McpError> {
        self.skills.read_resource_directory(&request.uri)
    }
}

fn db_path() -> String {
    if let Ok(p) = std::env::var("MEMORIA_DB") { return p; }
    if Path::new("/data").is_dir() { return "/data/memoria.db".to_string(); }
    std::env::current_exe().ok()
        .and_then(|p| p.parent().map(|d| d.join("memoria.db")))
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "memoria.db".to_string())
}

async fn health() -> &'static str { "ok" }

async fn auth_middleware(
    State(token): State<Arc<String>>,
    headers: HeaderMap,
    request: Request<axum::body::Body>,
    next: middleware::Next,
) -> Result<Response, StatusCode> {
    let ok = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(|v| v == token.as_str())
        .unwrap_or(false);
    if ok { Ok(next.run(request).await) } else { Err(StatusCode::UNAUTHORIZED) }
}

async fn serve_http(path: String) -> anyhow::Result<()> {
    let token = std::env::var("MCP_TOKEN")
        .map_err(|_| anyhow::anyhow!("MCP_TOKEN es obligatorio en modo --http"))?;
    if token.is_empty() { return Err(anyhow::anyhow!("MCP_TOKEN no puede estar vacio")); }
    let addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:3000".into());
    let addr: std::net::SocketAddr = addr.parse()?;

    let hosts: Vec<String> = std::env::var("MCP_ALLOWED_HOSTS")
        .unwrap_or_else(|_| "localhost,127.0.0.1,::1".into())
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let mcp: StreamableHttpService<Memoria, LocalSessionManager> = StreamableHttpService::new(
        move || Memoria::new(&path).map_err(|e| std::io::Error::other(e.to_string())),
        LocalSessionManager::default().into(),
        StreamableHttpServerConfig::default().with_allowed_hosts(hosts),
    );
    let protegido = Router::new()
        .route_service("/mcp", mcp)
        .layer(middleware::from_fn_with_state(Arc::new(token), auth_middleware));
    let app = Router::new()
        .route("/health", get(health))
        .merge(protegido);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("jorgito HTTP escuchando en {} (/mcp)", addr);
    axum::serve(listener, app)
        .with_graceful_shutdown(async { let _ = tokio::signal::ctrl_c().await; })
        .await?;
    Ok(())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .init();

    let path = db_path();
    tracing::info!("memoria en {}", path);

    if std::env::args().any(|a| a == "--http") {
        serve_http(path).await?;
    } else {
        let service = Memoria::new(&path)?.serve(stdio()).await?;
        service.waiting().await?;
    }
    Ok(())
}

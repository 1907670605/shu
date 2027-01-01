//! Standalone library, non-destructive V1 upgrades, and offline transfer.
use super::*;
pub(super) fn project() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let parent = exe.parent()?;
    match parent.file_name()?.to_str()? {
        "MacOS" | "examples" => parent.ancestors().nth(3).map(Path::to_path_buf),
        "bin" => parent.parent().map(Path::to_path_buf),
        "release" | "debug" => parent.ancestors().nth(2).map(Path::to_path_buf),
        _ => None,
    }
}
fn legacy() -> Option<PathBuf> {
    if std::env::var_os("NOVEL_HOME").is_some() {
        return None;
    }
    project().map(|d| d.join("local-data"))
}
pub(super) fn location() -> PathBuf {
    std::env::var_os("NOVEL_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            dirs::data_local_dir()
                .expect("系统无法定位本地数据目录")
                .join("NovelStudio")
        })
}

// Hold this handle for the entire operation, including any open SQLite
// connections. Only moving a book needs exclusive access to its directory.
pub(super) fn shelf_guard(root: &Path, moving: bool) -> Result<fs::File> {
    fs::create_dir_all(root)?;
    #[cfg(unix)]
    let handle = fs::File::open(root)?;
    #[cfg(not(unix))]
    let handle = {
        let path = root.join(".shelf.lock");
        ensure!(!path.is_symlink(), "无效书架锁");
        fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path)?
    };
    if moving {
        handle.try_lock().context("BUSY 书库正在使用，请稍后重试")?;
    } else {
        handle.lock_shared()?;
    }
    Ok(handle)
}

pub(super) fn trash(root: &Path) -> Result<PathBuf> {
    let dir = root.join("Trash");
    ensure!(!dir.is_symlink(), "INVALID_FILE 回收站不可为链接");
    Ok(dir)
}

pub(super) fn move_book(root: &Path, id: &str, a: &V, deleting: bool) -> Result<V> {
    let bin = trash(root)?;
    let live = root.join(id);
    let deleted = bin.join(id);
    let (src, dst) = if deleting {
        (&live, &deleted)
    } else {
        (&deleted, &live)
    };
    ensure!(
        !src.is_symlink() && src.is_dir(),
        "NOT_FOUND 请刷新书架后核对作品"
    );
    ensure!(
        !dst.is_symlink() && !dst.try_exists()?,
        "CONFLICT 目标已存在，未覆盖任何作品"
    );
    let title = req(a, "title")?;
    let revision = {
        let c = db(&src.join("novel.db"))?;
        let book = get(&c, "book")?;
        let revision = rev(&c)?;
        ensure!(
            book["title"] == title && a["base_rev"] == revision,
            "VERSION_CONFLICT 作品已变更，请刷新后核对书名及版本"
        );
        revision
    };
    if deleting {
        fs::create_dir_all(&bin)?;
    }
    // One same-volume rename preserves the DB, sidecars, versions and backups.
    fs::rename(src, dst).context("无法移动作品，已保留原目录")?;
    Ok(json!({"novel_id":id,"title":title,"book_rev":revision,"deleted":deleting}))
}
fn read_snapshot(path: &Path) -> Result<Connection> {
    ensure!(
        path.is_file() && !path.is_symlink(),
        "INVALID_FILE 无效来源"
    );
    let c = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    c.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA query_only=ON;")?;
    ensure!(
        matches!(
            c.query_row("pragma user_version", [], |r| r.get::<_, i32>(0))?,
            1 | 2
        ),
        "SCHEMA_MISMATCH 不支持的数据库版本"
    );
    verify(&c)?;
    let tables:i64=c.query_row("select count(*) from sqlite_schema where type='table' and name in ('records','versions','commits','search')",[],|r|r.get(0))?;
    let triggers: i64 = c.query_row(
        "select count(*) from sqlite_schema where type='trigger'",
        [],
        |r| r.get(0),
    )?;
    ensure!(
        tables == 4 && triggers == 0 && get(&c, "book")?["kind"] == "novel" && rev(&c)? > 0,
        "备份结构不完整"
    );
    Ok(c)
}
fn migrate(c: &mut Connection) -> Result<()> {
    let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let version = tx.query_row("pragma user_version", [], |r| r.get::<_, i32>(0))?;
    if version == 1 {
        // Never spread a V1 delta over every participant. Ambiguity stays visible.
        tx.execute_batch("UPDATE records SET doc=json_set(doc,'$.subject',
 CASE WHEN kind IN ('event','fact') AND json_array_length(doc,'$.links')=1 THEN json_extract(doc,'$.links[0]') ELSE '' END,
 '$.viewer','', '$.due','');
 UPDATE records SET doc=json_set(doc,'$.review',json('true')) WHERE kind IN ('event','fact')
 AND coalesce(json_extract(doc,'$.fields.属性'),'')<>'' AND coalesce(json_extract(doc,'$.subject'),'')='';
 PRAGMA user_version=2;")?;
    }
    ensure!(matches!(version, 1 | 2), "SCHEMA_MISMATCH");
    tx.commit()?;
    Ok(())
}
// Isolate the migration. Only publish a complete, checked database file.
fn materialize(src: &Connection, out: &Path, rename: bool) -> Result<()> {
    let tmp = out.with_extension(format!("{}.tmp", uid()));
    src.backup("main", &tmp, None)?;
    {
        let mut copy = Connection::open(&tmp)?;
        copy.execute_batch("PRAGMA trusted_schema=OFF")?;
        migrate(&mut copy)?;
        verify(&copy)?;
        if rename {
            copy.execute("update commits set rid='copy-'||rid", [])?;
            let book = get(&copy, "book")?;
            if book["locked"] != true {
                let rename = json!({"base_rev":rev(&copy)?,"request_id":uid(),"changes":[{"id":"book","expected_version":book["version"],"archived":false,"title":format!("{} · 恢复副本",s(&book,"title"))}]});
                let tx = copy.transaction()?;
                write(&tx, "apply_changes", &rename, true)?;
                tx.commit()?;
            }
        }
        copy.execute_batch("PRAGMA journal_mode=WAL; PRAGMA wal_checkpoint(TRUNCATE)")?;
        verify(&copy)?;
    }
    fs::hard_link(&tmp, out)?;
    fs::remove_file(tmp)?;
    Ok(())
}
pub(super) fn restore(root: &Path, path: &Path, identity: Option<&str>) -> Result<String> {
    let source = read_snapshot(path)?;
    let id = identity.map(str::to_owned).unwrap_or_else(uid);
    ensure!(
        !trash(root)?.join(&id).try_exists()?,
        "DELETED 该作品已在回收站中，请从回收站恢复"
    );
    let target = root.join(&id);
    ensure!(!target.is_symlink(), "目标目录不可为链接");
    fs::create_dir_all(&target)?;
    let result = materialize(&source, &target.join("novel.db"), identity.is_none());
    if let Err(e) = result {
        if !target.join("novel.db").is_file() {
            return Err(e);
        }
        ensure!(identity.is_some(), "未覆盖已存在的副本");
    }
    Ok(id)
}
pub(super) fn ensure_library(root: &Path) -> Result<()> {
    fs::create_dir_all(root)?;
    let Some(old) = legacy() else { return Ok(()) };
    if !old.is_dir() || old.is_symlink() || root == old {
        return Ok(());
    }
    let bin = trash(root)?;
    for ent in fs::read_dir(old)? {
        let ent = ent?;
        let id = ent.file_name().to_string_lossy().to_string();
        if !valid(&id)
            || !ent.file_type()?.is_dir()
            || root.join(&id).join("novel.db").exists()
            || bin.join(&id).try_exists()?
        {
            continue;
        }
        let src = ent.path().join("novel.db");
        if src.is_file() {
            restore(root, &src, Some(&id)).context("V1 作品迁移失败，已保留源文件")?;
        }
    }
    Ok(())
}
pub(super) fn transfer(name: &str, root: &Path) -> Result<V> {
    let inbox = root.join("Inbox");
    ensure!(!inbox.is_symlink(), "无效收件目录");
    fs::create_dir_all(&inbox)?;
    if name == "transfer_info" {
        return Ok(json!({"directory":root,"inbox":inbox,"legacy":legacy()}));
    }
    let mut imported = vec![];
    let mut errors = vec![];
    for file in backups(&inbox)? {
        let path = inbox.join(&file);
        let result = (|| -> Result<String> {
            let mut hash = Sha256::new();
            std::io::copy(&mut fs::File::open(&path)?, &mut hash)?;
            let hash = format!("{:x}", hash.finalize());
            let id = &hash[..32];
            ensure!(!root.join(id).join("novel.db").exists(), "已导入同一份备份");
            restore(root, &path, Some(id))
        })();
        match result {
            Ok(id) => imported.push(id),
            Err(e) => errors.push(format!("{file} · {e}")),
        }
    }
    Ok(json!({"imported":imported,"errors":errors}))
}


use anyhow::{Context, Result};
use serde::Serialize;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Clone, Serialize)]
struct EnvInfo {
    os: String,
    arch: String,
    os_version: String,
    cpu: String,
    ram_gb: Option<f64>,
    rustc: String,
    profile: String,
    app_version: String,
    timestamp: String,
}
#[derive(Clone, Serialize)]
struct StatSummary { runs: usize, min_ms: f64, max_ms: f64, avg_ms: f64, median_ms: f64, p95_ms: f64 }
#[derive(Clone, Serialize)]
struct BenchResult {
    group: String, name: String, dataset: String, status: String,
    details: serde_json::Value, metrics: serde_json::Value, notes: Vec<String>,
}
#[derive(Serialize)]
struct Report { environment: EnvInfo, config: serde_json::Value, results: Vec<BenchResult> }

fn summary(mut s: Vec<f64>) -> StatSummary {
    s.sort_by(|a,b| a.partial_cmp(b).unwrap());
    let runs=s.len();
    let min_ms=*s.first().unwrap_or(&0.0);
    let max_ms=*s.last().unwrap_or(&0.0);
    let avg_ms=if runs==0{0.0}else{s.iter().sum::<f64>()/runs as f64};
    let median_ms=if runs==0{0.0}else if runs%2==1{s[runs/2]}else{(s[runs/2-1]+s[runs/2])/2.0};
    let p95_idx=((runs as f64*0.95).ceil() as usize).saturating_sub(1).min(runs.saturating_sub(1));
    let p95_ms=*s.get(p95_idx).unwrap_or(&0.0);
    StatSummary{runs,min_ms,max_ms,avg_ms,median_ms,p95_ms}
}
fn dur_ms(d:Duration)->f64{d.as_secs_f64()*1000.0}
fn mem_rss_bytes() -> Option<u64> {
    unsafe {
        let mut usage: libc::rusage = std::mem::zeroed();
        if libc::getrusage(libc::RUSAGE_SELF, &mut usage) == 0 {
            let v = usage.ru_maxrss as u64;
            // macOS reports bytes
            Some(v)
        } else { None }
    }
}
fn cpu_time_ms() -> Option<(f64,f64)> {
    unsafe {
        let mut usage: libc::rusage = std::mem::zeroed();
        if libc::getrusage(libc::RUSAGE_SELF, &mut usage) == 0 {
            let u = usage.ru_utime.tv_sec as f64 * 1000.0 + usage.ru_utime.tv_usec as f64 / 1000.0;
            let s = usage.ru_stime.tv_sec as f64 * 1000.0 + usage.ru_stime.tv_usec as f64 / 1000.0;
            Some((u,s))
        } else { None }
    }
}
fn disk_free_bytes(path:&Path)->Option<u64> {
    let out = std::process::Command::new("df").arg("-k").arg(path).output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout);
    let line = s.lines().nth(1)?;
    let avail_k = line.split_whitespace().nth(3)?.parse::<u64>().ok()?;
    Some(avail_k*1024)
}
fn thread_count() -> Option<usize> {
    let out = std::process::Command::new("ps").arg("-M").arg("-p").arg(std::process::id().to_string()).output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout);
    let n = s.lines().count();
    if n>1 { Some(n-1) } else { None }
}
fn cmd_out(cmd:&str,args:&[&str])->String{
    std::process::Command::new(cmd).args(args).output().ok().and_then(|o| String::from_utf8(o.stdout).ok()).unwrap_or_default().trim().to_string()
}
fn env_info()->EnvInfo{
    let os_version=cmd_out("sw_vers", &["-productVersion"]);
    let cpu=cmd_out("sysctl", &["-n","machdep.cpu.brand_string"]);
    let mem_bytes=cmd_out("sysctl", &["-n","hw.memsize"]).parse::<f64>().ok();
    let rustc=cmd_out("rustc", &["-V"]);
    EnvInfo{os:std::env::consts::OS.into(), arch:std::env::consts::ARCH.into(), os_version, cpu,
        ram_gb:mem_bytes.map(|b|(b/1024.0/1024.0/1024.0*10.0).round()/10.0),
        rustc, profile: if cfg!(debug_assertions){"debug".into()} else {"release".into()},
        app_version: env!("CARGO_PKG_VERSION").into(), timestamp: chrono::Utc::now().to_rfc3339()}
}
fn ensure_dir(p:&Path)->Result<()> { fs::create_dir_all(p).with_context(|| format!("mkdir {}", p.display())) }
fn rm_rf(p:&Path){ let _=fs::remove_dir_all(p); }
fn write_file(path:&Path, size:usize, seed:u8)->Result<()>{
    if let Some(parent)=path.parent(){ ensure_dir(parent)?; }
    let mut f=fs::File::create(path)?; let buf=vec![seed; 8192.min(size).max(1)]; let mut left=size;
    while left>0 { let n=left.min(buf.len()); f.write_all(&buf[..n])?; left-=n; } Ok(())
}
fn make_flat(root:&Path, files:usize, file_size:usize)->Result<()>{
    ensure_dir(root)?;
    for i in 0..files { write_file(&root.join(format!("file_{i:06}.txt")), file_size, (i%251) as u8)?; }
    Ok(())
}
fn dir_size(root:&Path)->Result<(u64,usize)>{
    let mut bytes=0u64; let mut files=0usize; let mut stack=vec![root.to_path_buf()];
    while let Some(p)=stack.pop(){ for e in fs::read_dir(&p)? { let e=e?; let path=e.path(); let md=fs::symlink_metadata(&path)?; if md.is_dir(){ stack.push(path);} else { bytes+=md.len(); files+=1; } } }
    Ok((bytes,files))
}
fn copy_recursive(src:&Path,dst:&Path)->Result<()>{
    let md=fs::symlink_metadata(src)?;
    if md.is_dir(){ ensure_dir(dst)?; for e in fs::read_dir(src)? { let e=e?; copy_recursive(&e.path(), &dst.join(e.file_name()))?; } }
    else { if let Some(p)=dst.parent(){ ensure_dir(p)?; } fs::copy(src,dst)?; }
    Ok(())
}

fn bench_listing(root:&Path, label:&str, iters:usize)->Result<BenchResult>{
    let mut samples=vec![]; let mut first_batch_ms=vec![]; let mut counts=vec![];
    for _ in 0..iters {
        let t=Instant::now(); let mut first:Option<f64>=None; let mut total=0usize;
        rf_win::listing::list_dir(root,512,&||false,&mut |batch|{ if first.is_none(){first=Some(dur_ms(t.elapsed()));} total+=batch.len(); })
            .map_err(|e| anyhow::anyhow!("{}", e))?;
        samples.push(dur_ms(t.elapsed())); first_batch_ms.push(first.unwrap_or(0.0)); counts.push(total);
    }
    Ok(BenchResult{group:"listing".into(), name:label.into(), dataset:root.display().to_string(), status:"ok".into(),
        details:serde_json::json!({"entries_seen":counts.last().copied().unwrap_or(0),"iterations":iters}),
        metrics:serde_json::json!({"total_ms":summary(samples),"first_batch_ms":summary(first_batch_ms)}),
        notes:vec!["Uses rf_win::listing::list_dir (actual app listing API), batch=512.".into()]})
}

fn make_tracker() -> std::sync::Arc<rf_win::fileops::Tracker> {
    std::sync::Arc::new(rf_win::fileops::Tracker::new(Box::new(|_,_,_| {}), std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false))))
}

fn bench_copy_real(src:&Path, dst_root:&Path, label:&str, iters:usize)->Result<BenchResult>{
    let (bytes, files)=dir_size(src)?;
    let mut samples=vec![]; let mut peak_rss_delta=0u64; let mut cpu_user_ms=vec![]; let mut cpu_sys_ms=vec![];
    for i in 0..iters {
        let dst=dst_root.join(format!("run{i}")); rm_rf(&dst); ensure_dir(&dst)?;
        let sources: Vec<PathBuf> = fs::read_dir(src)?.map(|e| e.map(|e| e.path())).collect::<std::result::Result<_,_>>()?;
        let tracker = make_tracker();
        let rss_before = mem_rss_bytes().unwrap_or(0);
        let cpu0 = cpu_time_ms();
        let t=Instant::now();
        let ok = rf_win::fileops::transfer_tracked(rf_win::fileops::Transfer::Copy, &sources, &dst, tracker)?;
        let ms=dur_ms(t.elapsed());
        let cpu1 = cpu_time_ms();
        let rss_after = mem_rss_bytes().unwrap_or(0);
        peak_rss_delta = peak_rss_delta.max(rss_after.saturating_sub(rss_before));
        if let (Some((u0,s0)),Some((u1,s1)))=(cpu0,cpu1){ cpu_user_ms.push(u1-u0); cpu_sys_ms.push(s1-s0); }
        if !ok { anyhow::bail!("copy returned false"); }
        samples.push(ms);
        rm_rf(&dst);
    }
    let st=summary(samples.clone()); let mb=bytes as f64/1024.0/1024.0; let sdur=st.median_ms/1000.0;
    Ok(BenchResult{group:"copy".into(), name:label.into(), dataset:format!("{files} files, {:.2} MB", mb), status:"ok".into(),
        details:serde_json::json!({"bytes":bytes,"files":files,"iterations":iters,"engine":"rf_win::fileops::transfer_tracked (fastcopy)","thread_count_sample":thread_count()}),
        metrics:serde_json::json!({"total_ms":st,"samples_ms":samples,"throughput_mb_s": if sdur>0.0{mb/sdur}else{0.0},"files_per_s": if sdur>0.0{files as f64/sdur}else{0.0},"rss_delta_peak_bytes":peak_rss_delta,"rss_peak_bytes_process":mem_rss_bytes(),"cpu_user_ms": if cpu_user_ms.is_empty(){serde_json::Value::Null}else{serde_json::json!(summary(cpu_user_ms))},"cpu_sys_ms": if cpu_sys_ms.is_empty(){serde_json::Value::Null}else{serde_json::json!(summary(cpu_sys_ms))}}),
        notes:vec!["Uses REAL Chanta/Çanta copy engine: rf_win::fileops::transfer_tracked -> fastcopy.".into(),"CPU/RSS sampled at process level (getrusage); not per-interval sampling.".into()]})
}

fn bench_move_real(src_template:&Path, dst_root:&Path, label:&str, iters:usize)->Result<BenchResult>{
    let (bytes, files)=dir_size(src_template)?;
    let mut samples=vec![]; let mut cpu_user_ms=vec![]; let mut cpu_sys_ms=vec![]; let mut peak_rss_delta=0u64;
    for i in 0..iters {
        let src=dst_root.join(format!("src{i}")); let dst=dst_root.join(format!("dst{i}"));
        rm_rf(&src); rm_rf(&dst); copy_recursive(src_template,&src)?; ensure_dir(&dst)?;
        let sources: Vec<PathBuf> = fs::read_dir(&src)?.map(|e| e.map(|e| e.path())).collect::<std::result::Result<_,_>>()?;
        let tracker = make_tracker();
        let rss_before = mem_rss_bytes().unwrap_or(0);
        let cpu0=cpu_time_ms();
        let t=Instant::now();
        let ok = rf_win::fileops::transfer_tracked(rf_win::fileops::Transfer::Move, &sources, &dst, tracker)?;
        let ms=dur_ms(t.elapsed());
        let cpu1=cpu_time_ms();
        let rss_after=mem_rss_bytes().unwrap_or(0);
        peak_rss_delta=peak_rss_delta.max(rss_after.saturating_sub(rss_before));
        if let (Some((u0,s0)),Some((u1,s1)))=(cpu0,cpu1){ cpu_user_ms.push(u1-u0); cpu_sys_ms.push(s1-s0); }
        if !ok { anyhow::bail!("move returned false"); }
        samples.push(ms);
        rm_rf(&src); rm_rf(&dst);
    }
    let st=summary(samples.clone()); let mb=bytes as f64/1024.0/1024.0; let sdur=st.median_ms/1000.0;
    Ok(BenchResult{group:"move".into(), name:label.into(), dataset:format!("{files} files, {:.2} MB", mb), status:"ok".into(),
        details:serde_json::json!({"bytes":bytes,"files":files,"iterations":iters,"engine":"rf_win::fileops::transfer_tracked Move","same_volume":true,"thread_count_sample":thread_count()}),
        metrics:serde_json::json!({"total_ms":st,"samples_ms":samples,"throughput_mb_s": if sdur>0.0{mb/sdur}else{0.0},"files_per_s": if sdur>0.0{files as f64/sdur}else{0.0},"rss_delta_peak_bytes":peak_rss_delta,"cpu_user_ms": if cpu_user_ms.is_empty(){serde_json::Value::Null}else{serde_json::json!(summary(cpu_user_ms))},"cpu_sys_ms": if cpu_sys_ms.is_empty(){serde_json::Value::Null}else{serde_json::json!(summary(cpu_sys_ms))}}),
        notes:vec!["Uses REAL Chanta/Çanta move engine (same-volume). Same-volume may use rename/clone path; not reported as disk transfer throughput.".into(),"CPU/RSS sampled at process level (getrusage).".into()]})
}

fn bench_delete_real(src_template:&Path, work:&Path, label:&str, iters:usize)->Result<BenchResult>{
    let (_bytes, files)=dir_size(src_template)?;
    let mut samples=vec![]; let mut cpu_user_ms=vec![]; let mut cpu_sys_ms=vec![];
    for i in 0..iters {
        let src=work.join(format!("del{i}")); rm_rf(&src); copy_recursive(src_template,&src)?;
        let targets: Vec<PathBuf> = fs::read_dir(&src)?.map(|e| e.map(|e| e.path())).collect::<std::result::Result<_,_>>()?;
        let tracker = make_tracker();
        let cpu0=cpu_time_ms();
        let t=Instant::now();
        let ok = rf_win::fileops::delete_tracked(&targets, true, tracker)?;
        let ms=dur_ms(t.elapsed());
        let cpu1=cpu_time_ms();
        if let (Some((u0,s0)),Some((u1,s1)))=(cpu0,cpu1){ cpu_user_ms.push(u1-u0); cpu_sys_ms.push(s1-s0); }
        if !ok { anyhow::bail!("delete returned false"); }
        samples.push(ms);
        let _ = fs::remove_dir_all(&src);
    }
    let st=summary(samples.clone()); let sdur=st.median_ms/1000.0;
    Ok(BenchResult{group:"delete".into(), name:label.into(), dataset:format!("{files} files"), status:"ok".into(),
        details:serde_json::json!({"files":files,"iterations":iters,"permanent":true,"engine":"rf_win::fileops::delete_tracked","thread_count_sample":thread_count()}),
        metrics:serde_json::json!({"total_ms":st,"samples_ms":samples,"files_per_s": if sdur>0.0{files as f64/sdur}else{0.0},"cpu_user_ms": if cpu_user_ms.is_empty(){serde_json::Value::Null}else{serde_json::json!(summary(cpu_user_ms))},"cpu_sys_ms": if cpu_sys_ms.is_empty(){serde_json::Value::Null}else{serde_json::json!(summary(cpu_sys_ms))}}),
        notes:vec!["Uses REAL Chanta/Çanta delete engine (permanent delete) on temp data.".into(),"CPU sampled at process level (getrusage).".into()]})
}

fn bench_search_name(root:&Path, pattern:&str, label:&str, iters:usize)->Result<BenchResult>{
    let mut samples=vec![]; let mut hits=0usize;
    for _ in 0..iters {
        let q = rf_win::search::SearchQuery { root: root.to_path_buf(), pattern: pattern.to_string(), include_hidden: true, max_results: 100_000 };
        let t=Instant::now(); let mut found=0usize;
        let _stats = rf_win::search::search(&q, &|| false, &mut |batch| { found+=batch.len(); })?;
        samples.push(dur_ms(t.elapsed())); hits=found;
    }
    Ok(BenchResult{group:"search".into(), name:label.into(), dataset:root.display().to_string(), status:"ok".into(),
        details:serde_json::json!({"pattern":pattern,"hits":hits,"iterations":iters}),
        metrics:serde_json::json!({"total_ms":summary(samples)}),
        notes:vec!["Uses rf_win::search::search (actual implementation) on temp dataset.".into()]})
}

fn bench_archive_extract_zip(files:usize, file_size:usize, iters:usize)->Result<BenchResult>{
    let base=std::env::temp_dir().join(format!("chanta-bench-arch-{}", std::process::id()));
    rm_rf(&base); ensure_dir(&base)?; let src=base.join("src"); ensure_dir(&src)?;
    for i in 0..files { write_file(&src.join(format!("f{i:04}.txt")), file_size, (i%251) as u8)?; }
    let archive=base.join("test.zip");
    { let f=fs::File::create(&archive)?; let mut w=zip::ZipWriter::new(f);
      let opt=zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
      for i in 0..files { let name=format!("f{i:04}.txt"); w.start_file(name,opt)?; let data=vec![(i%251) as u8; file_size]; w.write_all(&data)?; }
      w.finish()?; }
    let mut samples=vec![];
    for i in 0..iters { let out=base.join(format!("out{i}")); rm_rf(&out); ensure_dir(&out)?; let t=Instant::now();
        rf_archive::extract_with(&archive,&out,&rf_archive::Options::default(), &mut |_|{}, &|| false)?; samples.push(dur_ms(t.elapsed())); rm_rf(&out); }
    let st=summary(samples); let mb=(files*file_size) as f64/1024.0/1024.0; let s=st.median_ms/1000.0;
    let archive_bytes=fs::metadata(&archive).map(|m|m.len()).unwrap_or(0);
    rm_rf(&base);
    Ok(BenchResult{group:"archive".into(), name:format!("zip_extract_{files}_files").into(), dataset:format!("{files} files x {file_size}B deflated"), status:"ok".into(),
        details:serde_json::json!({"files":files,"file_size":file_size,"archive_bytes":archive_bytes}),
        metrics:serde_json::json!({"total_ms":st,"throughput_mb_s": if s>0.0{mb/s}else{0.0}}),
        notes:vec!["Uses rf_archive::extract_with (actual implementation).".into()]})
}

fn bench_archive_list_zip(files:usize, file_size:usize, iters:usize)->Result<BenchResult>{
    let base=std::env::temp_dir().join(format!("chanta-bench-archlist-{}", std::process::id()));
    rm_rf(&base); ensure_dir(&base)?; let archive=base.join("test.zip");
    { let f=fs::File::create(&archive)?; let mut w=zip::ZipWriter::new(f);
      let opt=zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
      for i in 0..files { let name=format!("dir{:02}/f{i:04}.txt", i%10); w.start_file(name,opt)?; let data=vec![(i%251) as u8; file_size]; w.write_all(&data)?; }
      w.finish()?; }
    let mut samples=vec![]; let mut count=0usize;
    for _ in 0..iters { let t=Instant::now(); let entries=rf_archive::list(&archive)?; count=entries.len(); samples.push(dur_ms(t.elapsed())); }
    rm_rf(&base);
    Ok(BenchResult{group:"archive".into(), name:format!("zip_list_{files}_entries").into(), dataset:format!("{files} entries"), status:"ok".into(),
        details:serde_json::json!({"entries":count,"iterations":iters}),
        metrics:serde_json::json!({"total_ms":summary(samples)}),
        notes:vec!["Uses rf_archive::list (actual implementation).".into()]})
}

fn skipped(group:&str,name:&str,dataset:&str,reason:&str)->BenchResult{
    BenchResult{group:group.into(),name:name.into(),dataset:dataset.into(),status:"skipped".into(),details:serde_json::json!({}),metrics:serde_json::json!({}),notes:vec![reason.into()]}
}

pub fn run() -> Result<()> {
    let mut args=std::env::args().skip(1);
    let mut out_dir=PathBuf::from("docs/benchmarks");
    let mut quick=false;
    let mut phase3=false;
    while let Some(a)=args.next(){
        match a.as_str(){
            "--out" => { if let Some(v)=args.next(){ out_dir=PathBuf::from(v);} }
            "--quick" => quick=true,
            "--phase3" => phase3=true,
            "--help"|"-h" => { println!("Usage: rf-bench [--out docs/benchmarks] [--quick] [--phase3]"); return Ok(()); }
            _ => {}
        }
    }
    let iters = if quick {3} else {5};
    ensure_dir(&out_dir)?;
    let env=env_info();
    let mut results=Vec::<BenchResult>::new();
    let base=std::env::temp_dir().join(format!("chanta-bench-{}", std::process::id()));
    rm_rf(&base); ensure_dir(&base)?;
    let free = disk_free_bytes(std::env::temp_dir().as_path()).unwrap_or(0);

    // Listing benchmarks
    for &n in &[100usize, 1000, 10_000] {
        let d=base.join(format!("flat_{n}")); rm_rf(&d); make_flat(&d,n,64)?;
        match bench_listing(&d, &format!("list_dir_{n}_files"), iters) { Ok(mut r)=>{ r.metrics["rss_peak_bytes"]=serde_json::json!(mem_rss_bytes()); results.push(r) }, Err(e)=>results.push(skipped("listing",&format!("list_dir_{n}_files"),&d.display().to_string(),&format!("error: {e:#}"))) }
        rm_rf(&d);
    }
    for &n in &[50_000usize, 100_000usize] {
        let reps = if quick {1} else {5};
        let d=base.join(format!("flat_{n}")); rm_rf(&d); make_flat(&d,n,0)?;
        match bench_listing(&d, &format!("list_dir_{n}_files"), reps) { Ok(mut r)=>{ r.metrics["rss_peak_bytes"]=serde_json::json!(mem_rss_bytes()); results.push(r) }, Err(e)=>results.push(skipped("listing",&format!("list_dir_{n}_files"),&d.display().to_string(),&format!("error: {e:#}"))) }
        rm_rf(&d);
    }

    // Real copy/move/delete (small)
    let copy_src=base.join("copy_src"); rm_rf(&copy_src); make_flat(&copy_src,1000,4096)?;
    let copy_dst=base.join("copy_dst"); rm_rf(&copy_dst); ensure_dir(&copy_dst)?;
    match bench_copy_real(&copy_src,&copy_dst,"copy_1000_x_4kb_real_engine", iters) { Ok(r)=>results.push(r), Err(e)=>results.push(skipped("copy","copy_1000_x_4kb_real_engine","1000x4KB",&format!("error: {e:#}"))) }
    rm_rf(&copy_dst);
    let move_work=base.join("move_work"); rm_rf(&move_work); ensure_dir(&move_work)?;
    match bench_move_real(&copy_src,&move_work,"move_1000_x_4kb_same_volume_real_engine", iters) { Ok(r)=>results.push(r), Err(e)=>results.push(skipped("move","move_1000_x_4kb_same_volume_real_engine","1000x4KB",&format!("error: {e:#}"))) }
    rm_rf(&move_work);
    let del_work=base.join("del_work"); rm_rf(&del_work); ensure_dir(&del_work)?;
    match bench_delete_real(&copy_src,&del_work,"delete_1000_x_4kb_permanent_real_engine", iters) { Ok(r)=>results.push(r), Err(e)=>results.push(skipped("delete","delete_1000_x_4kb_permanent_real_engine","1000x4KB",&format!("error: {e:#}"))) }
    rm_rf(&del_work);
    rm_rf(&copy_src);

    // Phase 3 deeper real-engine scenarios (safe sizes)
    if phase3 {
        // 10k x 4KB copy/move/delete
        let src10k=base.join("src10k"); rm_rf(&src10k); make_flat(&src10k,10_000,4096)?;
        let dst=base.join("dst10k"); rm_rf(&dst); ensure_dir(&dst)?;
        match bench_copy_real(&src10k,&dst,"copy_10000_x_4kb_real_engine", 5) { Ok(r)=>results.push(r), Err(e)=>results.push(skipped("copy","copy_10000_x_4kb_real_engine","10000x4KB",&format!("error: {e:#}"))) }
        rm_rf(&dst);
        let mw=base.join("mw10k"); rm_rf(&mw); ensure_dir(&mw)?;
        match bench_move_real(&src10k,&mw,"move_10000_x_4kb_same_volume_real_engine", 5) { Ok(r)=>results.push(r), Err(e)=>results.push(skipped("move","move_10000_x_4kb_same_volume_real_engine","10000x4KB",&format!("error: {e:#}"))) }
        rm_rf(&mw);
        let dw=base.join("dw10k"); rm_rf(&dw); ensure_dir(&dw)?;
        match bench_delete_real(&src10k,&dw,"delete_10000_x_4kb_permanent_real_engine", 5) { Ok(r)=>results.push(r), Err(e)=>results.push(skipped("delete","delete_10000_x_4kb_permanent_real_engine","10000x4KB",&format!("error: {e:#}"))) }
        rm_rf(&dw); rm_rf(&src10k);

        // 1000 x 1MB medium copy
        let src1m=base.join("src1m"); rm_rf(&src1m); make_flat(&src1m,1000,1024*1024)?;
        let dst=base.join("dst1m"); rm_rf(&dst); ensure_dir(&dst)?;
        match bench_copy_real(&src1m,&dst,"copy_1000_x_1mb_real_engine", 5) { Ok(r)=>results.push(r), Err(e)=>results.push(skipped("copy","copy_1000_x_1mb_real_engine","1000x1MB",&format!("error: {e:#}"))) }
        rm_rf(&dst); rm_rf(&src1m);

        // Mixed dataset: 10000 files, sizes 1KB..64KB deterministic
        let srcmix=base.join("srcmix"); rm_rf(&srcmix); ensure_dir(&srcmix)?;
        for i in 0..10_000usize { let sz = 1024 + (i % 64) * 1024; write_file(&srcmix.join(format!("f_{i:05}.bin")), sz, (i%251) as u8)?; }
        let dst=base.join("dstmix"); rm_rf(&dst); ensure_dir(&dst)?;
        match bench_copy_real(&srcmix,&dst,"copy_10000_mixed_1kb_64kb_real_engine", 5) { Ok(r)=>results.push(r), Err(e)=>results.push(skipped("copy","copy_10000_mixed_1kb_64kb_real_engine","10000 mixed 1KB-64KB",&format!("error: {e:#}"))) }
        rm_rf(&dst);
        let mw=base.join("mwmix"); rm_rf(&mw); ensure_dir(&mw)?;
        match bench_move_real(&srcmix,&mw,"move_10000_mixed_1kb_64kb_same_volume_real_engine", 5) { Ok(r)=>results.push(r), Err(e)=>results.push(skipped("move","move_10000_mixed_1kb_64kb_same_volume_real_engine","10000 mixed 1KB-64KB",&format!("error: {e:#}"))) }
        rm_rf(&mw);
        let dw=base.join("dwmix"); rm_rf(&dw); ensure_dir(&dw)?;
        match bench_delete_real(&srcmix,&dw,"delete_10000_mixed_1kb_64kb_permanent_real_engine", 5) { Ok(r)=>results.push(r), Err(e)=>results.push(skipped("delete","delete_10000_mixed_1kb_64kb_permanent_real_engine","10000 mixed 1KB-64KB",&format!("error: {e:#}"))) }
        rm_rf(&dw); rm_rf(&srcmix);

        // 1GB file (only if enough space for src+dst+margin)
        let need = 3u64 * 1024 * 1024 * 1024;
        if free > need {
            let srcg=base.join("src1g"); rm_rf(&srcg); ensure_dir(&srcg)?; write_file(&srcg.join("big_1gb.bin"), 1024*1024*1024, 7)?;
            let dst=base.join("dst1g"); rm_rf(&dst); ensure_dir(&dst)?;
            match bench_copy_real(&srcg,&dst,"copy_1_x_1gb_real_engine", 3) { Ok(r)=>results.push(r), Err(e)=>results.push(skipped("copy","copy_1_x_1gb_real_engine","1x1GB",&format!("error: {e:#}"))) }
            rm_rf(&dst); rm_rf(&srcg);
        } else {
            results.push(skipped("copy","copy_1_x_1gb_real_engine","1x1GB",&format!("skipped: insufficient free disk space ({} bytes free, need ~{})", free, need)));
        }
        // 5GB/10GB intentionally skipped by default in this environment
        results.push(skipped("copy","copy_1_x_5gb_real_engine","1x5GB","skipped: heavy scenario; run manually with --phase3 on machine with ample space/time"));
        results.push(skipped("copy","copy_1_x_10gb_real_engine","1x10GB","skipped: heavy scenario; run manually with --phase3 on machine with ample space/time"));
        results.push(skipped("copy","copy_50000_x_4kb_real_engine","50000x4KB","skipped in this run to limit time/disk churn; harness supports it"));
        results.push(skipped("move","move_cross_volume_real_engine","various","skipped: requires second mounted volume; manual"));
        results.push(skipped("delete","trash_restore_real_engine","various","skipped: Trash/restore is destructive to user-visible Trash semantics; manual"));

        // Search/index architecture note
        results.push(skipped("search_index","index_build_100k_480k_1m","indexed names","Architecture: rf-mac/src/search.rs is filesystem traversal (walk). rf-mac/src/indexer.rs builds in-memory/persistent name index (search/search_ranked). Full 100k/480k/1M index benchmark not run in this quick phase3; needs dedicated dataset+time budget."));
    }

    // Search benchmark (filesystem traversal)
    let search_root=base.join("search_root"); rm_rf(&search_root);
    for i in 0..5000usize { let sub=search_root.join(format!("sub_{:02}", i%50)); ensure_dir(&sub)?; write_file(&sub.join(format!("report_{i:05}.txt")), 32, (i%251) as u8)?; }
    match bench_search_name(&search_root, "report", "search_name_substring_5000", iters) { Ok(r)=>results.push(r), Err(e)=>results.push(skipped("search","search_name_substring_5000","5000 files",&format!("error: {e:#}"))) }
    match bench_search_name(&search_root, "*.txt", "search_glob_5000", iters) { Ok(r)=>results.push(r), Err(e)=>results.push(skipped("search","search_glob_5000","5000 files",&format!("error: {e:#}"))) }
    rm_rf(&search_root);

    // Archive benchmarks
    match bench_archive_list_zip(1000, 128, iters) { Ok(r)=>results.push(r), Err(e)=>results.push(skipped("archive","zip_list_1000_entries","1000 entries",&format!("error: {e:#}"))) }
    match bench_archive_extract_zip(1000, 256, iters) { Ok(r)=>results.push(r), Err(e)=>results.push(skipped("archive","zip_extract_1000_files","1000 files",&format!("error: {e:#}"))) }

    results.push(skipped("ui","cold_warm_startup_large_dir_scroll_tab_switch","GUI","Manual: use Instruments Time Profiler + os_signpost; not automated in headless harness."));
    results.push(skipped("finder_compare","finder_copy_listing_search","same datasets","Manual comparison required; do not fabricate Finder numbers."));

    rm_rf(&base);

    let report=Report{environment:env.clone(), config:serde_json::json!({"iterations_default":iters,"quick":quick,"phase3":phase3,"temp_base":std::env::temp_dir().display().to_string(),"disk_free_bytes_at_start":free}), results:results.clone()};
    let (json_name, md_name) = if phase3 { ("benchmark-phase3.json","benchmark-phase3.md") } else { ("bench-results.json","bench-results.md") };
    let json_path=out_dir.join(json_name);
    let md_path=out_dir.join(md_name);
    fs::write(&json_path, serde_json::to_string_pretty(&report)?)?;
    if phase3 {
        fs::write(out_dir.join("benchmark-phase3-environment.json"), serde_json::to_string_pretty(&env)?)?;
    }
    let mut md=String::new();
    md.push_str(if phase3 {"# Çanta/Chanta Benchmark Phase 3\n\n"} else {"# Çanta/Chanta Benchmark Results\n\n"});
    md.push_str(&format!("- Timestamp: {}\n", report.environment.timestamp));
    md.push_str(&format!("- OS: {} {} ({})\n", report.environment.os, report.environment.os_version, report.environment.arch));
    md.push_str(&format!("- CPU: {}\n", report.environment.cpu));
    md.push_str(&format!("- RAM: {:?} GB\n", report.environment.ram_gb));
    md.push_str(&format!("- Rust: {}\n", report.environment.rustc));
    md.push_str(&format!("- Profile: {}\n", report.environment.profile));
    md.push_str(&format!("- Iterations default: {} (quick={})\n", iters, quick));
    md.push_str(&format!("- Free disk at start: {} bytes\n\n", free));
    md.push_str("| Group | Benchmark | Dataset | Status | Median ms | P95 ms | Notes |\n");
    md.push_str("|---|---|---|---:|---:|---:|---|\n");
    for r in &results {
        let median=r.metrics.get("total_ms").and_then(|v|v.get("median_ms")).and_then(|v|v.as_f64()).map(|v|format!("{v:.2}")).unwrap_or_else(||"-".into());
        let p95=r.metrics.get("total_ms").and_then(|v|v.get("p95_ms")).and_then(|v|v.as_f64()).map(|v|format!("{v:.2}")).unwrap_or_else(||"-".into());
        let note=r.notes.first().cloned().unwrap_or_default().replace('|',"/");
        md.push_str(&format!("| {} | {} | {} | {} | {} | {} | {} |\n", r.group,r.name,r.dataset.replace('|',"/"),r.status,median,p95,note));
    }
    md.push_str("\n## Raw Metrics\n\n```json\n");
    md.push_str(&serde_json::to_string_pretty(&report.results)?);
    md.push_str("\n```\n");
    fs::write(&md_path, md)?;
    println!("Wrote {}", json_path.display());
    println!("Wrote {}", md_path.display());
    Ok(())
}

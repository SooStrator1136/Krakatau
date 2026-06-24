use anyhow::bail;
use anyhow::Result;
use clap::Parser;
use std::path::PathBuf;

use crate::file_input_util;
use crate::file_output_util::Writer;
use crate::lib::decompile;
use crate::lib::DecompilerOptions;
use crate::lib::ParserOptions;

#[derive(Parser)]
pub struct DecompilerCli {
    input: PathBuf,
    #[clap(short, long, parse(from_os_str))]
    out: Option<PathBuf>,

    #[clap(long)]
    no_short_code_attr: bool,

    #[clap(long, parse(from_os_str))]
    path: Vec<PathBuf>,

    #[clap(long)]
    skip_errors: bool,

    #[clap(long)]
    fail_fast: bool,

    #[clap(long)]
    dynamic_mode: bool,

    #[clap(long)]
    add_throws: bool,

    #[clap(long)]
    java_version: Option<String>,

    #[clap(long)]
    dump_ssa: bool,

    #[clap(long)]
    only_method: Option<String>,
}

pub fn decompiler_main(cli: DecompilerCli) -> Result<()> {
    let opts = DecompilerOptions {
        paths: cli.path,
        dynamic_mode: cli.dynamic_mode,
        add_throws: cli.add_throws,
        java_version: cli.java_version,
        dump_ssa: cli.dump_ssa,
        only_method: cli.only_method,
    };
    let parse_opts = ParserOptions {
        no_short_code_attr: cli.no_short_code_attr,
    };

    let mut writer = match &cli.out {
        Some(out) => Writer::new(out)?,
        None => Writer::Stdout(std::io::stdout()),
    };
    let mut error_count = 0;
    file_input_util::read_files(&cli.input, "class", |fname, data| {
        if cli.out.is_some() {
            println!("decompile {}", fname);
        }

        let (name, out) = match decompile(data, parse_opts, &opts) {
            Ok(v) => v,
            Err(err) => {
                error_count += 1;

                if cli.fail_fast {
                    eprintln!("Parse error in {}: {}", fname, err);
                    bail!("Aborting after first error (fail-fast)");
                }
                if cli.skip_errors {
                    eprintln!("Skipping {} due to parse error: {}", fname, err);
                } else {
                    eprintln!("Parse error in {}: {}", fname, err);
                }
                return Ok(());
            }
        };
        let name = name.map(|name| format!("{}.java", name));
        writer.write(name.as_deref(), &out)?;
        Ok(())
    })?;

    if error_count > 0 {
        bail!("Finished with {} errors", error_count);
    }
    Ok(())
}

mod descriptor;

use anyhow::anyhow;
use anyhow::Result;

use crate::lib::classfile;
use crate::lib::classfile::ParserOptions;
use crate::lib::parse_utf8;

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct DecompilerOptions {
    pub paths: Vec<std::path::PathBuf>,
    pub dynamic_mode: bool,
    pub add_throws: bool,
    pub java_version: Option<String>,
    pub dump_ssa: bool,
    pub only_method: Option<String>,
}

pub fn decompile(data: &[u8], parse_opts: ParserOptions, _opts: &DecompilerOptions) -> Result<(Option<String>, Vec<u8>)> {
    let parsed = classfile::parse(data, parse_opts).map_err(|e| anyhow!("{}", e.0))?;
    let name = parsed.cp.clsutf(parsed.this).and_then(parse_utf8);
    let out = write_stub(name.as_deref()).into_bytes();
    Ok((name, out))
}

fn write_stub(name: Option<&str>) -> String {
    let body = match name {
        Some(internal) => {
            let dotted = internal.replace('/', ".");
            match dotted.rsplit_once('.') {
                Some((pkg, simple)) => format!("// {}\n\npackage {};\n\npublic class {} {{}}\n", dotted, pkg, simple),
                None => format!("// {}\n\npublic class {} {{}}\n", dotted, dotted),
            }
        }
        None => "// <unknown class name>\n\npublic class Unknown {}\n".to_string(),
    };
    format!("// Decompiled by Krakatau2\n{}", body)
}

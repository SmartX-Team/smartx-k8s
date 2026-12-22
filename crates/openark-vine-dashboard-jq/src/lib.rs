pub mod error;

use std::fmt;

use jaq_core::{
    Compiler, Ctx, Vars,
    data::JustLut,
    load::{Arena, File, Loader, import},
    unwrap_valr,
};
use jaq_json::Val;
use serde_json::Value;

use self::error::{Error, FileReports, Result, compile_errors, load_errors};

type Filter = ::jaq_core::Filter<JustLut<Val>>;

#[derive(Copy, Clone, Debug, Default)]
pub struct Settings {
    pub null_input: bool,
    pub raw_input: bool,
    pub slurp: bool,
}

pub fn run(filter: &str, input: &str, settings: &Settings) -> Result<Value> {
    let mut vals = vec![];
    process(filter, input, settings, |val| vals.push(val))?;

    match &vals[..] {
        [] => Ok(Value::Null),
        [val] => convert_value(val),
        [_, ..] => vals
            .iter()
            .map(convert_value)
            .collect::<Result<_>>()
            .map(Value::Array),
    }
}

fn convert_value(val: &Val) -> Result<Value> {
    ::serde_json::from_str(&val.to_string()).map_err(Error::Json)
}

fn process(filter: &str, input: &str, settings: &Settings, mut f: impl FnMut(Val)) -> Result<()> {
    let (_vals, filter) = parse::<&str>(filter, &[]).map_err(Error::Report)?;

    let inputs: Box<dyn Iterator<Item = _>> = if settings.null_input {
        Box::new(core::iter::once(Ok(Val::Null)))
    } else {
        read_str(settings, input)
    };
    for x in inputs {
        let x = x.map_err(Error::Hifijson)?;
        let ctx = Ctx::<JustLut<Val>>::new(&filter.lut, Vars::new([]));
        for y in filter.id.run((ctx, x)).map(unwrap_valr) {
            f(y.map_err(Error::Jaq)?);
        }
    }
    Ok(())
}

fn parse<V>(code: &str, vars: &[V]) -> Result<(Vec<Val>, Filter), Vec<FileReports>>
where
    V: fmt::Display,
{
    let arena = Arena::default();
    let loader = Loader::new(
        ::jaq_core::defs()
            .chain(::jaq_std::defs())
            .chain(::jaq_json::defs()),
    );
    let modules = loader
        .load(&arena, File { path: (), code })
        .map_err(load_errors)?;
    import(&modules, |_path| Err("file loading not supported".into())).map_err(load_errors)?;

    let vals = Vec::new();

    let vars: Vec<_> = vars.iter().map(|v| format!("${v}")).collect();
    let compiler = Compiler::default()
        .with_funs(
            ::jaq_core::funs()
                .chain(::jaq_std::funs())
                .chain(::jaq_json::funs()),
        )
        .with_global_vars(vars.iter().map(|v| v.as_str()));
    let filter = compiler.compile(modules).map_err(compile_errors)?;
    Ok((vals, filter))
}

fn read_str<'a>(
    settings: &Settings,
    input: &'a str,
) -> Box<dyn Iterator<Item = Result<Val, String>> + 'a> {
    if settings.raw_input {
        Box::new(raw_input(settings.slurp, input).map(|s| Ok(Val::from(s.to_owned()))))
    } else {
        let vals = json_slice(input.as_bytes());
        Box::new(collect_if(settings.slurp, vals))
    }
}

fn raw_input(slurp: bool, input: &str) -> impl Iterator<Item = &str> {
    if slurp {
        Box::new(core::iter::once(input))
    } else {
        Box::new(input.lines()) as Box<dyn Iterator<Item = _>>
    }
}

fn json_slice(slice: &[u8]) -> impl Iterator<Item = Result<Val, String>> + '_ {
    ::jaq_json::read::parse_many(slice).map(|v| v.map_err(|e| e.to_string()))
}

fn collect_if<'a, T: 'a + FromIterator<T>, E: 'a>(
    slurp: bool,
    iter: impl Iterator<Item = Result<T, E>> + 'a,
) -> Box<dyn Iterator<Item = Result<T, E>> + 'a> {
    if slurp {
        Box::new(core::iter::once(iter.collect()))
    } else {
        Box::new(iter)
    }
}

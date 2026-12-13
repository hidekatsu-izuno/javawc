//! Registration views built from the merged Servlet deployment descriptor.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::servlet_context_settings as abi,
        bytecode::{
            collections,
            concat::word,
            exceptions::{Builtin, PAYLOAD},
            link::{Linker, NULL_REF},
        },
        http::{BinaryDeployment, BinaryRegistration},
    },
};

use super::{
    Class, context_settings,
    emit::{cast, get, lookup_pairs, set},
    parameters::map_from_pairs,
};

mod dynamic;
pub(super) use dynamic::Source;
mod init_parameters;
mod mappings;

pub(super) const SERVLETS: u32 = 6;
pub(super) const FILTERS: u32 = 7;
pub(super) const SERVLET_SUPPLIED: u32 = 6;
pub(super) const SERVLET_ACTIVE: u32 = 7;
pub(super) const UNAVAILABLE_UNTIL: u32 = 8;
pub(super) const SUPPLIED: u32 = 4;
pub(super) const ACTIVE: u32 = 5;
const PARAMETERS: u32 = 1;
pub(super) const SERVLET_SLOT: u32 = 3;
const FILTER_SLOT: u32 = 3;
pub(super) const LOAD_ON_STARTUP: u32 = 5;

pub(super) struct Plan {
    pairs: u32,
    servlets: Catalog,
    filters: Catalog,
    parameters: init_parameters::Map,
}

struct Catalog {
    class: u32,
    entries: Vec<Entry>,
}

struct Entry {
    name: u32,
    class_name: u32,
    params: Vec<u32>,
    extra: Extra,
}

enum Extra {
    Servlet {
        slot: i32,
        run_as: Option<u32>,
        startup: i32,
    },
    Filter {
        slot: i32,
    },
}

impl Plan {
    pub(super) fn new<R: Read + Seek>(
        deployment: &BinaryDeployment,
        linker: &mut Linker<R>,
    ) -> Result<Self> {
        let pairs = linker.classes.load("[Ljava/lang/Object;")?;
        let servlets = deployment
            .servlets
            .iter()
            .enumerate()
            .map(|(slot, entry)| {
                let run_as = entry.run_as.as_deref().map(|role| word(role, linker));
                Entry::new(
                    entry,
                    Extra::Servlet {
                        slot: slot as i32,
                        run_as,
                        startup: entry.load_on_startup.unwrap_or(-1),
                    },
                    linker,
                )
            })
            .collect();
        let filters = deployment
            .filters
            .iter()
            .enumerate()
            .map(|(slot, entry)| Entry::new(entry, Extra::Filter { slot: slot as i32 }, linker))
            .collect();
        Ok(Self {
            pairs,
            servlets: Catalog {
                class: linker.builtin_instance(Builtin::Servlet(Class::ServletRegistrationImpl)),
                entries: servlets,
            },
            filters: Catalog {
                class: linker.builtin_instance(Builtin::Servlet(Class::FilterRegistrationImpl)),
                entries: filters,
            },
            parameters: init_parameters::Map::new(linker)?,
        })
    }

    pub(super) fn emit(&self, code: &mut Vec<W<'static>>) {
        const PARAMETER_MAP: u32 = 0;
        for catalogue in [&self.servlets, &self.filters] {
            for registration in &catalogue.entries {
                code.extend([W::Call(registration.name), W::Call(registration.name)]);
                self.parameters.allocate(PARAMETER_MAP, code);
                for pair in registration.params.chunks_exact(2) {
                    code.extend([
                        W::LocalGet(PARAMETER_MAP),
                        W::Call(pair[0]),
                        W::Call(pair[1]),
                        W::Call(self.parameters.put),
                        W::Drop,
                    ]);
                }
                code.push(W::LocalGet(PARAMETER_MAP));
                code.push(W::Call(registration.class_name));
                match &registration.extra {
                    Extra::Servlet {
                        slot,
                        run_as,
                        startup,
                    } => {
                        code.push(W::I32Const(*slot));
                        code.push(run_as.map_or(W::RefNull(NULL_REF), W::Call));
                        code.extend([
                            W::I32Const(*startup),
                            W::RefNull(NULL_REF),
                            W::RefNull(NULL_REF),
                            W::I64Const(0),
                        ]);
                    }
                    Extra::Filter { slot } => code.extend([
                        W::I32Const(*slot),
                        W::RefNull(NULL_REF),
                        W::RefNull(NULL_REF),
                    ]),
                }
                code.push(W::StructNew(catalogue.class));
            }
            code.push(W::ArrayNewFixed {
                array_type_index: self.pairs,
                array_size: (catalogue.entries.len() * 2) as u32,
            });
        }
    }

    pub(super) fn parameters(
        &self,
        context: u32,
        global: u32,
        filter: bool,
        slot: usize,
        code: &mut Vec<W<'static>>,
    ) {
        let class = self.entry(context, global, filter, slot, code);
        code.push(W::StructGet {
            struct_type_index: class,
            field_index: PARAMETERS,
        });
    }

    fn entry(
        &self,
        context: u32,
        global: u32,
        filter: bool,
        slot: usize,
        code: &mut Vec<W<'static>>,
    ) -> u32 {
        let class = if filter {
            self.filters.class
        } else {
            self.servlets.class
        };
        code.extend([
            W::GlobalGet(global),
            cast(context),
            W::StructGet {
                struct_type_index: context,
                field_index: catalogue_field(filter),
            },
            cast(self.pairs),
            W::I32Const((slot * 2 + 1) as i32),
            W::ArrayGet(self.pairs),
            cast(class),
        ]);
        class
    }
}

impl Entry {
    fn new<R: Read + Seek>(
        entry: &BinaryRegistration,
        extra: Extra,
        linker: &mut Linker<R>,
    ) -> Self {
        Self {
            name: word(&entry.name, linker),
            class_name: word(&entry.class.replace('/', "."), linker),
            params: entry
                .params
                .iter()
                .flat_map(|(name, value)| [word(name, linker), word(value, linker)])
                .collect(),
            extra,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    AddServlet(Source),
    AddFilter(Source),
    Lookup(bool),
    Catalog(bool),
    Parameters,
    Parameter,
    ParameterNames,
    SetParameter,
    SetParameters,
    AsyncSupported(bool),
    LoadOnStartup,
    RunAs,
    SetSecurity,
    ServletMappings(bool),
    FilterMappings(bool),
    AddFilterMappings(bool),
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let locals = match self {
            Self::AddFilter(source) => source.add(true, class, linker, code)?,
            Self::AddServlet(source) => source.add(false, class, linker, code)?,
            Self::Lookup(filter) => {
                let array = linker.classes.load("[Ljava/lang/Object;")?;
                lookup_pairs(class, catalogue_field(filter), array, linker, code);
                vec![PAYLOAD, ValType::I32]
            }
            Self::Catalog(filter) => {
                let array = linker.classes.load("[Ljava/lang/Object;")?;
                code.extend(get(class, catalogue_field(filter), 0));
                code.push(W::LocalSet(1));
                map_from_pairs(array, 1, class, linker, code)?;
                vec![PAYLOAD, PAYLOAD, ValType::I32]
            }
            Self::Parameters => init_parameters::snapshot(class, linker, code)?,
            Self::Parameter => init_parameters::parameter(class, linker, code)?,
            Self::ParameterNames => init_parameters::names(class, linker, code)?,
            Self::SetParameter => init_parameters::set_one(class, linker, code)?,
            Self::SetParameters => init_parameters::set_all(class, linker, code)?,
            Self::AsyncSupported(filter) => {
                let (enable, disable, slot) = if filter {
                    (
                        abi::FILTER_ASYNC_ENABLE,
                        abi::FILTER_ASYNC_DISABLE,
                        FILTER_SLOT,
                    )
                } else {
                    (
                        abi::SERVLET_ASYNC_ENABLE,
                        abi::SERVLET_ASYNC_DISABLE,
                        SERVLET_SLOT,
                    )
                };
                code.extend([
                    W::I32Const(enable),
                    W::I32Const(disable),
                    W::LocalGet(1),
                    W::Select,
                ]);
                code.extend(get(class, slot, 0));
                context_settings::configure_after_arguments(linker, code);
                Vec::new()
            }
            Self::RunAs => {
                code.extend([W::LocalGet(0), cast(class), W::LocalGet(1), set(class, 4)]);
                Vec::new()
            }
            Self::LoadOnStartup => {
                context_settings::check_starting(linker, code);
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    set(class, LOAD_ON_STARTUP),
                ]);
                Vec::new()
            }
            Self::SetSecurity => mappings::set_security(class, linker, code)?,
            Self::ServletMappings(add) => mappings::servlet_mappings(class, add, linker, code)?,
            Self::FilterMappings(servlet_names) => {
                mappings::filter_mappings(class, servlet_names, linker, code)?
            }
            Self::AddFilterMappings(servlet_names) => {
                mappings::add_filter_mappings(class, servlet_names, linker, code)?
            }
        };
        Ok(locals)
    }
}

fn catalogue_field(filter: bool) -> u32 {
    if filter { FILTERS } else { SERVLETS }
}

fn mapping_set<R: Read + Seek>(
    class: u32,
    array: u32,
    patterns: u32,
    result: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let list = linker.builtin_instance(Builtin::Collections(collections::Class::ArrayList));
    let set = Builtin::Collections(collections::Class::LinkedHashSet);
    let set_class = linker.classes.load_builtin(set);
    let set_type = linker.builtin_instance(set);
    let init = linker
        .construct(
            class,
            &MethodRef {
                class: set.name().into(),
                name: "<init>".into(),
                descriptor: "(Ljava/util/Collection;)V".into(),
            },
            set_class,
            set_class,
        )?
        .expect("LinkedHashSet constructor");
    code.extend([
        W::LocalSet(patterns),
        W::StructNewDefault(set_type),
        W::LocalTee(result),
        W::I32Const(0),
        W::LocalGet(patterns),
        W::LocalGet(patterns),
        cast(array),
        W::ArrayLen,
        W::StructNew(list),
        W::Call(init),
        W::LocalGet(result),
    ]);
    Ok(())
}

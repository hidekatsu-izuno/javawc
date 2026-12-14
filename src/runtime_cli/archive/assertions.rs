//! Launcher assertion directives and the mutable settings of each Java class loader.

use std::collections::HashMap;

use javawc::wasm::archive_runtime::{ASSERTION_OPTIONS_ENV, Import, MODULE, assertions as abi};
use wasmtime::{Caller, ExternRef, Linker, Result, Rooted, bail, error::Context};

use super::{
    Runtime,
    http::{GuestArray, units},
};

const DOT: u16 = b'.' as u16;

#[derive(Clone, Default)]
struct Settings {
    default_enabled: bool,
    unnamed_package: Option<bool>,
    classes: HashMap<Vec<u16>, bool>,
    packages: HashMap<Vec<u16>, bool>,
}

impl Settings {
    fn directive_for(&self, name: &[u16], launcher: bool) -> Option<bool> {
        if let Some(&enabled) = self.classes.get(name) {
            return Some(enabled);
        }
        let mut separators = name
            .iter()
            .enumerate()
            .rev()
            .filter_map(|(index, &unit)| (unit == DOT).then_some(index))
            .peekable();
        if separators.peek().is_none() {
            // The native launcher uses an empty package name. Java's mutable map
            // checks the null key for classes in the unnamed package.
            return if launcher {
                self.packages.get(&[] as &[u16]).copied()
            } else {
                self.unnamed_package
            };
        }
        separators
            .filter(|&index| index > 0)
            .find_map(|index| self.packages.get(&name[..index]).copied())
    }

    fn update(&mut self, operation: i32, name: Option<Vec<u16>>, enabled: bool) -> Result<()> {
        match (operation, name) {
            (abi::DEFAULT, _) => self.default_enabled = enabled,
            (abi::CLASS, Some(name)) => {
                self.classes.insert(name, enabled);
            }
            (abi::CLASS, None) => {} // No binary class has a null name.
            (abi::PACKAGE, Some(name)) => {
                self.packages.insert(name, enabled);
            }
            (abi::PACKAGE, None) => self.unnamed_package = Some(enabled),
            (abi::CLEAR, _) => *self = Self::default(),
            _ => bail!("unknown assertion status operation {operation}"),
        }
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Launch {
    system_enabled: bool,
    user: Settings,
}

impl Launch {
    pub fn from_environment(environment: &[(String, String)]) -> Self {
        let mut launch = Self::default();
        let arguments = environment
            .iter()
            .rev()
            .find_map(|(key, value)| (key == ASSERTION_OPTIONS_ENV).then_some(value))
            .and_then(|json| serde_json::from_str::<Vec<String>>(json).ok());
        for option in arguments
            .iter()
            .flatten()
            .filter_map(|option| Flag::parse(option))
        {
            match option {
                Flag::User(enabled) => launch.user.default_enabled = enabled,
                Flag::System(enabled) => launch.system_enabled = enabled,
                Flag::Class(name, enabled) => {
                    launch.user.classes.insert(launcher_name(name), enabled);
                }
                Flag::Package(name, enabled) => {
                    launch.user.packages.insert(launcher_name(name), enabled);
                }
            }
        }
        launch
    }

    fn default_enabled(&self, system: bool) -> bool {
        if system {
            self.system_enabled
        } else {
            self.user.default_enabled
        }
    }
}

fn launcher_name(name: &str) -> Vec<u16> {
    name.encode_utf16()
        .map(|unit| if unit == b'/' as u16 { DOT } else { unit })
        .collect()
}

enum Flag<'a> {
    User(bool),
    System(bool),
    Class(&'a str, bool),
    Package(&'a str, bool),
}

impl<'a> Flag<'a> {
    fn parse(option: &'a str) -> Option<Self> {
        match option {
            "-esa" | "-enablesystemassertions" => return Some(Self::System(true)),
            "-dsa" | "-disablesystemassertions" => return Some(Self::System(false)),
            _ => {}
        }
        let (key, target) = option
            .split_once(':')
            .map_or((option, None), |(key, target)| (key, Some(target)));
        let enabled = match key {
            "-ea" | "-enableassertions" => true,
            "-da" | "-disableassertions" => false,
            _ => return None,
        };
        Some(match target {
            None => Self::User(enabled),
            Some(target) => match target.strip_suffix("...") {
                Some(package) => Self::Package(package, enabled),
                None => Self::Class(target, enabled),
            },
        })
    }
}

pub(in crate::runtime_cli) fn is_switch(option: &str) -> bool {
    Flag::parse(option).is_some()
}

pub(in crate::runtime_cli) fn enables(option: &str) -> bool {
    matches!(
        Flag::parse(option),
        Some(Flag::User(true) | Flag::System(true) | Flag::Class(_, true) | Flag::Package(_, true))
    )
}

type Handle = Rooted<ExternRef>;

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::DesiredAssertionStatus.name(),
        move |mut caller: Caller<'_, T>,
              state: Option<Handle>,
              name: GuestArray,
              system: i32|
              -> Result<i32> {
            let system = system != 0;
            if state.is_none() {
                let launch = &runtime(caller.data_mut()).assertions;
                if launch.user.classes.is_empty()
                    && launch.user.packages.is_empty()
                    && !launch.default_enabled(system)
                {
                    return Ok(0);
                }
            }
            let name = units(&mut caller, &name)?;
            let enabled = if let Some(state) = state {
                let settings = state
                    .data(&caller)?
                    .and_then(|settings| settings.downcast_ref::<Settings>())
                    .context("invalid class loader assertion state")?;
                settings
                    .directive_for(&name, false)
                    .unwrap_or(settings.default_enabled)
            } else {
                let launch = &runtime(caller.data_mut()).assertions;
                name.first() != Some(&(b'[' as u16))
                    && launch
                        .user
                        .directive_for(&name, true)
                        .unwrap_or_else(|| launch.default_enabled(system))
            };
            Ok(i32::from(enabled))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::UpdateAssertionStatus.name(),
        move |mut caller: Caller<'_, T>,
              state: Option<Handle>,
              name: Option<GuestArray>,
              operation: i32,
              enabled: i32|
              -> Result<Handle> {
            let name = name.map(|array| units(&mut caller, &array)).transpose()?;
            if let Some(state) = state {
                let settings = state
                    .data_mut(&mut caller)?
                    .and_then(|settings| settings.downcast_mut::<Settings>())
                    .context("invalid class loader assertion state")?;
                settings.update(operation, name, enabled != 0)?;
                return Ok(state);
            }
            let mut settings = if operation == abi::CLEAR {
                Settings::default()
            } else {
                runtime(caller.data_mut()).assertions.user.clone()
            };
            settings.update(operation, name, enabled != 0)?;
            ExternRef::new(&mut caller, settings)
        },
    )?;
    Ok(())
}

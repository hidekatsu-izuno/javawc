//! Class version checks shared by archive loading and ClassLoader.defineClass.
use super::{ClassVersion, JavaVersion};
use std::fmt;

#[derive(Debug, Clone, Copy)]
pub struct UnsupportedVersion {
    version: ClassVersion,
    target: JavaVersion,
}

impl ClassVersion {
    pub(crate) fn validate(
        self,
        target: JavaVersion,
        preview: bool,
    ) -> Result<(), UnsupportedVersion> {
        let last = target.release() + 44;
        // Java 8 permits any minor below its maximum major. Java 11 added
        // preview versions and checks the minor of every major after 45.
        // Current releases accept historical minor versions through 55.
        let valid_minor = self.minor == 0
            || match target {
                JavaVersion::Java8 => self.major < last,
                JavaVersion::Java11 => {
                    self.major == 45 || (preview && self.major == last && self.minor == u16::MAX)
                }
                _ => self.major < 56 || (preview && self.major == last && self.minor == u16::MAX),
            };
        if (45..=last).contains(&self.major) && valid_minor {
            Ok(())
        } else {
            Err(UnsupportedVersion {
                version: self,
                target,
            })
        }
    }
}

impl UnsupportedVersion {
    /// The VM only knows the requested name when it reads the class header.
    pub fn message(self, internal_name: Option<&str>) -> String {
        let ClassVersion { major, minor } = self.version;
        let last = self.target.release() + 44;
        let name = internal_name.unwrap_or("<Unknown>");
        let header = format!("{name} (class file version {major}.{minor})");
        if self.target != JavaVersion::Java8 {
            if major < 45 {
                return format!("{header} was compiled with an invalid major version");
            }
            if minor == u16::MAX && (major <= last || self.target == JavaVersion::Java11) {
                return if major == last {
                    format!(
                        "Preview features are not enabled for {header}. Try running with '--enable-preview'"
                    )
                } else {
                    format!(
                        "{header} was compiled with preview features that are unsupported. This version of the Java Runtime only recognizes preview features for class file version {last}.65535"
                    )
                };
            }
            if major <= last {
                return format!("{header} was compiled with an invalid non-zero minor version");
            }
        }
        let reason = if self.target == JavaVersion::Java8 && internal_name.is_none() {
            format!("Unsupported class file version {major}.{minor}")
        } else {
            format!(
                "{name} has been compiled by a more recent version of the Java Runtime (class file version {major}.{minor})"
            )
        };
        format!(
            "{reason}, this version of the Java Runtime only recognizes class file versions up to {last}.0"
        )
    }
}

impl fmt::Display for UnsupportedVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ClassVersion { major, minor } = self.version;
        write!(f, "classfile version {major}.{minor} ")?;
        if minor == u16::MAX && (56..=self.target.release() + 44).contains(&major) {
            f.write_str("requires a matching release with preview enabled")
        } else {
            write!(f, "is unsupported for Java {}", self.target.release())
        }
    }
}
impl std::error::Error for UnsupportedVersion {}

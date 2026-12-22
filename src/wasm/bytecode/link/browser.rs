//! Link a display entry and retain its chosen host in the artifact.
use super::*;
use crate::java::classfile::ClassFile;

pub fn compile_binary_browser<R: Read + Seek>(
    archive: BinaryArchive<R>,
    target: JavaVersion,
    preview: bool,
    remap: bool,
    selection: &str,
) -> Result<Vec<u8>> {
    compile_binary_display(
        archive,
        target,
        preview,
        remap,
        selection,
        archive_runtime::DisplayTarget::Web,
    )
}

pub fn compile_binary_display<R: Read + Seek>(
    mut archive: BinaryArchive<R>,
    target: JavaVersion,
    preview: bool,
    remap: bool,
    selection: &str,
    display: archive_runtime::DisplayTarget,
) -> Result<Vec<u8>> {
    let section = match display {
        archive_runtime::DisplayTarget::Web => archive_runtime::BROWSER_SECTION,
        archive_runtime::DisplayTarget::Desktop => archive_runtime::DESKTOP_SECTION,
    };
    ensure!(
        archive.kind() == Kind::Jar,
        "display compilation requires a plain JAR"
    );
    let (kind, binary) = selection
        .split_once(':')
        .context("missing display entry kind")?;
    match kind {
        "main" | "applet" => {}
        _ => bail!("invalid display entry kind"),
    }
    let index = archive.class_index();
    let name = binary.replace('.', "/");
    let &(unit, entry) = index
        .candidates(&name)
        .first()
        .with_context(|| format!("missing class {binary}"))?;
    let file = ClassFile::read(&archive.read_entry(unit, entry)?, target, preview)?;
    ensure!(file.access & PUBLIC != 0, "{binary} must be public");
    let applet = kind == "applet";
    if applet {
        ensure!(
            file.access & ABSTRACT == 0
                && file
                    .methods
                    .iter()
                    .any(|m| m.name == "<init>" && m.descriptor == "()V" && m.access & PUBLIC != 0),
            "{binary} must be concrete with a public no-argument constructor"
        );
    } else {
        ensure!(
            file.methods.iter().any(|m| m.name == "main"
                && m.descriptor == command::MAIN_DESCRIPTOR
                && m.access & (PUBLIC | STATIC) == PUBLIC | STATIC),
            "{binary} must declare public static void main(String[])"
        );
    }
    // Report unavailable display types before the command launcher turns
    // linkage errors into deferred startup diagnostics.
    // javac can retain an unused Class constant for e.g. KeyEvent.VK_S
    // even though the MenuShortcut constructor takes an inlined integer.
    for class in file
        .member_owners()
        .chain(file.super_class.iter().chain(&file.interfaces).cloned())
    {
        let ty = class.trim_start_matches('[');
        let ty = ty
            .strip_prefix('L')
            .and_then(|s| s.strip_suffix(';'))
            .unwrap_or(ty);
        if (ty.starts_with("java/awt/") || ty.starts_with("java/applet/"))
            && Builtin::provided(ty, target.release(), false).is_none()
        {
            bail!(
                "{} is currently unsupported by the Rust display runtime",
                ty.replace('/', ".")
            );
        }
    }
    let mut linker = Linker::deployment(archive, target, preview, remap);
    linker.configure_deployment()?;
    linker.browser = Some(super::super::desktop::widgets::Display::new(
        &mut linker,
        applet,
    ));
    let launch = if applet {
        let initial = linker.classes.load(&name)?;
        let base = linker.classes.load("java/applet/Applet")?;
        ensure!(
            linker.classes.is_subclass(initial, base),
            "{binary} is not an Applet subclass"
        );
        linker.classes.allocate(initial)?;
        linker.allocated.insert(initial);
        let constructor = linker.request(Task::Method(MethodRef {
            class: name,
            name: CONSTRUCTOR.into(),
            descriptor: "()V".into(),
        }));
        let init = super::super::documents::virtual_call(
            Builtin::Beans(super::super::beans::Class::Applet),
            "init",
            "()V",
            &mut linker,
        )?;
        Launch::Run(command::Entry {
            initial,
            boot: false,
            args: false,
            discard_result: false,
            initialize: linker.initialize(initial),
            receiver: Some((initial, constructor)),
            main: DispatchTarget::Method(init),
        })
    } else {
        command_launch(&mut linker, name, false, target, preview)?
    };
    let main = linker.request(Task::Main(launch));
    let root = linker.request(Task::Start(main));
    emit_archive(
        linker,
        &[("_start", root)],
        &[
            (archive_runtime::COMMAND_SECTION, &[]),
            (section, selection.as_bytes()),
        ],
    )
}

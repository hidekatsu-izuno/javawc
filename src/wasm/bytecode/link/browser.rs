//! Link a GUI entry and its peers in one module. The runtime selects headless
//! or browser display without class lookup or recompilation.
use super::*;
use crate::java::{
    classfile::ClassFile,
    compiler::{
        classpath::ClassPath,
        emit::{self, SourceFile},
    },
};

const VIEW: &str = include_str!("browser/View.java");

pub fn compile_binary_browser<R: Read + Seek>(
    mut archive: BinaryArchive<R>,
    target: JavaVersion,
    preview: bool,
    remap: bool,
    selection: &str,
) -> Result<Vec<u8>> {
    ensure!(
        archive.kind() == Kind::Jar,
        "browser compilation requires a plain JAR"
    );
    let (kind, binary) = selection
        .split_once(':')
        .context("missing display entry kind")?;
    let name = binary.replace('.', "/");
    let index = archive.class_index();
    ensure!(
        !index
            .names()
            .iter()
            .any(|n| n.starts_with("javawc/browser/")),
        "reserved browser package"
    );
    let mut read = |class: &str| -> Result<ClassFile> {
        let &(unit, entry) = index
            .candidates(class)
            .first()
            .with_context(|| format!("missing class {}", class.replace('/', ".")))?;
        ClassFile::read(&archive.read_entry(unit, entry)?, target, preview)
    };
    let file = read(&name)?;
    ensure!(file.access & PUBLIC != 0, "{binary} must be public");
    let (launch, declaration) = match kind {
        "applet" => {
            ensure!(
                file.access & ABSTRACT == 0
                    && file.methods.iter().any(|m| m.name == "<init>"
                        && m.descriptor == "()V"
                        && m.access & PUBLIC != 0),
                "{binary} must be concrete with a public no-argument constructor"
            );
            let mut parent = file.super_class;
            let mut seen = HashSet::new();
            while parent.as_deref() != Some("java/applet/Applet") {
                let next = parent.context("expected an Applet subclass")?;
                ensure!(
                    !next.starts_with("java/") && seen.insert(next.clone()),
                    "{binary} is not an Applet subclass"
                );
                parent = read(&next)?.super_class;
            }
            (
                "applet = new Target();",
                "class Target extends View.Applet {}",
            )
        }
        "main" => {
            ensure!(
                file.methods.iter().any(|m| m.name == "main"
                    && m.descriptor == command::MAIN_DESCRIPTOR
                    && m.access & (PUBLIC | STATIC) == PUBLIC | STATIC),
                "{binary} must declare public static void main(String[])"
            );
            (
                "Target.main(args);",
                "class Target { public static void main(String[] args) {} }",
            )
        }
        _ => bail!("invalid display entry kind"),
    };

    // Use ordinary guest Java classes for the UI and listeners. Link symbolic
    // types in descriptors and Class constants only, preserving string literals.
    let mut aliases = HashMap::new();
    for class in [
        "java/applet/Applet",
        "java/applet/Applet$AccessibleApplet",
        "java/awt/Panel$AccessibleAWTPanel",
        "java/awt/Container$AccessibleAWTContainer",
        "java/awt/Component$AccessibleAWTComponent",
        "java/awt/Button$AccessibleAWTButton",
        "java/awt/Checkbox$AccessibleAWTCheckbox",
        "java/awt/Choice$AccessibleAWTChoice",
        "java/awt/Scrollbar$AccessibleAWTScrollBar",
        "java/awt/ScrollPane$AccessibleAWTScrollPane",
        "java/awt/Window$AccessibleAWTWindow",
        "java/awt/Frame$AccessibleAWTFrame",
        "java/awt/Dialog$AccessibleAWTDialog",
        "java/awt/Label$AccessibleAWTLabel",
        "java/awt/Canvas$AccessibleAWTCanvas",
        "java/awt/MenuComponent$AccessibleAWTMenuComponent",
        "java/awt/MenuBar$AccessibleAWTMenuBar",
        "java/awt/MenuItem$AccessibleAWTMenuItem",
        "java/awt/Menu$AccessibleAWTMenu",
        "java/awt/PopupMenu$AccessibleAWTPopupMenu",
        "java/awt/CheckboxMenuItem$AccessibleAWTCheckboxMenuItem",
        "java/awt/List$AccessibleAWTList",
        "java/awt/List$AccessibleAWTList$AccessibleAWTListChild",
        "java/awt/EventQueue",
        "java/awt/Dimension",
        "java/awt/Cursor",
        "java/awt/FontMetrics",
        "java/awt/geom/Dimension2D",
        "java/awt/Component",
        "java/awt/ComponentOrientation",
        "java/awt/Container",
        "java/awt/Panel",
        "java/awt/Window",
        "java/awt/event/WindowEvent",
        "java/awt/event/WindowListener",
        "java/awt/event/WindowAdapter",
        "java/awt/Frame",
        "java/awt/Dialog",
        "java/awt/MenuContainer",
        "java/awt/MenuComponent",
        "java/awt/MenuBar",
        "java/awt/Menu",
        "java/awt/PopupMenu",
        "java/awt/MenuItem",
        "java/awt/MenuShortcut",
        "java/awt/CheckboxMenuItem",
        "java/awt/Canvas",
        "java/awt/Button",
        "java/awt/Label",
        "java/awt/TextField",
        "java/awt/TextComponent",
        "java/awt/TextComponent$AccessibleAWTTextComponent",
        "java/awt/TextField$AccessibleAWTTextField",
        "java/awt/TextArea$AccessibleAWTTextArea",
        "java/awt/Checkbox",
        "java/awt/CheckboxGroup",
        "java/awt/ItemSelectable",
        "java/awt/Choice",
        "java/awt/List",
        "java/awt/TextArea",
        "java/awt/Scrollbar",
        "java/awt/ScrollPane",
        "java/awt/ScrollPaneAdjustable",
        "java/awt/CardLayout",
        "java/awt/Adjustable",
        "java/awt/GridLayout",
        "java/awt/AWTEvent",
        "java/awt/event/ItemEvent",
        "java/awt/event/ItemListener",
        "java/awt/event/TextEvent",
        "java/awt/event/TextListener",
        "java/awt/event/AdjustmentListener",
        "java/awt/event/AdjustmentEvent",
        "java/awt/event/ComponentEvent",
        "java/awt/event/ContainerListener",
        "java/awt/event/ContainerAdapter",
        "java/awt/event/ContainerEvent",
        "java/awt/KeyboardFocusManager",
        "java/awt/FocusTraversalPolicy",
        "java/awt/ContainerOrderFocusTraversalPolicy",
        "java/awt/DefaultFocusTraversalPolicy",
        "java/awt/event/ComponentListener",
        "java/awt/event/ComponentAdapter",
        "java/awt/event/InputEvent",
        "java/awt/event/KeyEvent",
        "java/awt/event/MouseEvent",
        "java/awt/event/MouseWheelEvent",
        "java/awt/event/MouseWheelListener",
        "java/awt/event/FocusEvent",
        "java/awt/event/MouseListener",
        "java/awt/event/MouseAdapter",
        "java/awt/event/MouseMotionListener",
        "java/awt/event/MouseMotionAdapter",
        "java/awt/event/KeyListener",
        "java/awt/event/KeyAdapter",
        "java/awt/event/FocusListener",
        "java/awt/event/FocusAdapter",
        "java/awt/event/ActionListener",
        "java/awt/event/ActionEvent",
        "java/awt/LayoutManager",
        "java/awt/LayoutManager2",
        "java/awt/GridBagLayout",
        "java/awt/GridBagConstraints",
        "java/awt/Insets",
        "java/awt/FlowLayout",
        "java/awt/BorderLayout",
    ] {
        let simple = class.rsplit('/').next().unwrap();
        aliases.insert(class.to_owned(), format!("javawc/browser/View${simple}"));
    }

    // The temporary declaration lets the compiler type-check the launcher
    // without inserting user-controlled class names into Java source.
    aliases.insert("javawc/browser/Target".to_owned(), name);
    let source = VIEW.replace("/* launch */", launch) + declaration;
    let text = source.encode_utf16().collect::<Vec<_>>();
    let release = JavaVersion::Java8;
    // Accessibility interfaces reference these types in the platform interface.
    // Supply type declarations for attribution only. The aliases above bind
    // the AWT signatures to guest classes. Plain text has no attributes.
    let cursor: Vec<_> = "package java.awt; public class Cursor {}".encode_utf16().collect();
    let metrics: Vec<_> = "package java.awt; public class FontMetrics {}".encode_utf16().collect();
    let attributes: Vec<_> = "package javax.swing.text; public interface AttributeSet {}".encode_utf16().collect();
    let classes = emit::compile(
        &[
            SourceFile { file_name: "View.java", text: &text },
            SourceFile { file_name: "Cursor.java", text: &cursor },
            SourceFile { file_name: "FontMetrics.java", text: &metrics },
            SourceFile { file_name: "AttributeSet.java", text: &attributes },
        ],
        release,
        &ClassPath::with_platform(release),
    )
    .context("compiling browser peers")?;
    archive.add_generated_classes(
        "javawc-browser.jar",
        classes
            .into_iter()
            .filter(|c| c.internal_name.starts_with("javawc/browser/View"))
            .map(|c| (c.internal_name, c.bytes))
            .collect(),
    )?;

    let mut linker = Linker::deployment(archive, target, preview, remap);
    linker.classes.browser_names = Some(aliases.into());
    linker.configure_deployment()?;
    let launch = command_launch(
        &mut linker,
        "javawc/browser/View".into(),
        false,
        target,
        preview,
    )?;
    let main = linker.request(Task::Main(launch));
    let root = linker.request(Task::Start(main));
    emit_archive(
        linker,
        &[("_start", root)],
        &[
            (archive_runtime::COMMAND_SECTION, &[]),
            (archive_runtime::BROWSER_SECTION, selection.as_bytes()),
        ],
    )
}

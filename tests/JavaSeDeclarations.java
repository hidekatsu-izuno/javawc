import java.io.IOException;
import java.io.PrintWriter;
import java.lang.classfile.*;
import java.lang.module.ModuleFinder;
import java.net.URI;
import java.nio.file.*;
import java.util.*;

import static java.lang.reflect.Modifier.*;

// Runs only in the reference JDK. No reference classes are linked into javawc.
public class JavaSeDeclarations {
    static final ClassFile parser = ClassFile.of();
    static final int KIND = INTERFACE | ClassFile.ACC_ENUM | ClassFile.ACC_ANNOTATION;
    static final int SYNTHETIC = ClassFile.ACC_SYNTHETIC;
    static final Path modules = FileSystems.getFileSystem(URI.create("jrt:/")).getPath("/modules");

    // Scope applies to the reference inventory and missing-member list only.
    // The JDK module descriptors still describe the original platform.
    static final Set<String> EXCLUDED_PACKAGES = Set.of(
            "java.applet", "javax.swing", "java.awt.datatransfer", "java.awt.desktop",
            "java.awt.dnd", "java.awt.event", "java.awt.im");

    static boolean inScope(String pkg) {
        return EXCLUDED_PACKAGES.stream().noneMatch(root -> pkg.equals(root) || pkg.startsWith(root + "."));
    }

    // java.awt mixes desktop controls with offscreen rendering and print output.
    // Nested types follow their enclosing type. HeadlessException and the
    // graphics environment remain observable on servers without a display.
    static final Set<String> SERVER_AWT = Set.of(
            "AWTError", "AWTException", "AlphaComposite", "BasicStroke", "Color", "Composite",
            "CompositeContext", "Dimension", "Font", "FontFormatException", "FontMetrics",
            "GradientPaint", "Graphics", "Graphics2D", "GraphicsConfiguration", "GraphicsDevice",
            "GraphicsEnvironment", "HeadlessException", "Image", "ImageCapabilities", "Insets",
            "JobAttributes", "LinearGradientPaint", "MediaTracker", "MultipleGradientPaint",
            "PageAttributes", "Paint", "PaintContext", "Point", "Polygon", "PrintGraphics",
            "PrintJob", "RadialGradientPaint", "Rectangle", "RenderingHints", "Shape", "Stroke",
            "SystemColor", "TexturePaint", "Toolkit", "Transparency");

    static boolean inScope(String pkg, String simpleName) {
        int nested = simpleName.indexOf('$');
        String outer = nested < 0 ? simpleName : simpleName.substring(0, nested);
        if (pkg.equals("java.awt")) return SERVER_AWT.contains(outer)
                && !simpleName.equals("GraphicsDevice$WindowTranslucency");
        return !pkg.equals("java.awt.image") || !outer.equals("BufferStrategy");
    }

    // Keep offscreen image and font APIs without counting desktop operations
    // such as drag recognition and input method highlights on the same class.
    static boolean memberInScope(String owner, String name) {
        return switch (owner) {
            case "java/awt/Toolkit" -> switch (name) {
                case "<init>", "getDefaultToolkit", "getProperty", "getFontList", "getFontMetrics",
                     "getImage", "createImage", "prepareImage", "checkImage", "getColorModel" -> true;
                default -> false;
            };
            case "java/awt/GraphicsDevice" -> switch (name) {
                case "isFullScreenSupported", "setFullScreenWindow", "getFullScreenWindow",
                     "isDisplayChangeSupported", "setDisplayMode", "getDisplayMode", "getDisplayModes",
                     "isWindowTranslucencySupported" -> false;
                default -> true;
            };
            case "java/awt/GraphicsConfiguration" ->
                    !name.equals("getBufferCapabilities") && !name.equals("isTranslucencyCapable");
            default -> true;
        };
    }

    record Type(int flags, String owner, Map<String, Integer> members) {}
    static boolean visible(int flags) {
        return (flags & (PUBLIC | PROTECTED)) != 0 && (flags & SYNTHETIC) == 0;
    }

    // PreviewFeature has CLASS retention. Reflection omits it, so inspect
    // the reference classfile for the selected release, including members
    // of otherwise stable classes.
    static boolean preview(AttributedElement element) {
        return element.findAttribute(Attributes.runtimeInvisibleAnnotations())
                .stream().flatMap(a -> a.annotations().stream())
                .anyMatch(a -> a.className().equalsString("Ljdk/internal/javac/PreviewFeature;"));
    }

    static Type read(Path path, boolean platformReference) throws IOException {
        var model = parser.parse(path);
        if (platformReference && preview(model)) return null;
        int flags = model.flags().flagsMask();
        String owner = null;
        var table = model.findAttribute(Attributes.innerClasses());
        if (table.isPresent()) {
            for (var entry : table.get().classes()) {
                if (entry.innerClass().asInternalName().equals(model.thisClass().asInternalName())) {
                    flags = entry.flagsMask();
                    owner = entry.outerClass().map(c -> c.asInternalName()).orElse(null);
                    break;
                }
            }
        }
        String declaringClass = model.thisClass().asInternalName();
        var members = new TreeMap<String, Integer>();
        for (var method : model.methods()) {
            int f = method.flags().flagsMask();
            String name = method.methodName().stringValue();
            if (platformReference && preview(method)) continue;
            if (visible(f) && (f & ClassFile.ACC_BRIDGE) == 0 && memberInScope(declaringClass, name))
                members.put("M " + name + method.methodType().stringValue(), f);
        }
        for (var field : model.fields()) {
            int f = field.flags().flagsMask();
            String name = field.fieldName().stringValue();
            if (platformReference && preview(field)) continue;
            if (visible(f) && memberInScope(declaringClass, name))
                members.put("F " + name + " " + field.fieldType().stringValue(), f);
        }
        return new Type(flags, owner, members);
    }

    static boolean exposed(Map<String, Type> types, String name) {
        while (name != null) {
            Type type = types.get(name);
            if (type == null || !visible(type.flags())) return false;
            name = type.owner();
        }
        return true;
    }

    static boolean matches(int expected, int actual, int mask) {
        return (expected & mask) == (actual & mask) && (!isPublic(expected) || isPublic(actual));
    }

    static class Counts {
        int types, methods, fields, foundTypes, foundMethods, foundFields;
        void add(Counts c) {
            types += c.types;
            methods += c.methods;
            fields += c.fields;
            foundTypes += c.foundTypes;
            foundMethods += c.foundMethods;
            foundFields += c.foundFields;
        }
        void print(String name) {
            System.out.printf("| %s | %d/%d | %d/%d | %d/%d |%n",
                name, foundTypes, types, foundMethods, methods, foundFields, fields);
        }
    }

    static Counts compare(Path runtime, String module, String pkg, PrintWriter missing) throws IOException {
        return compare(modules.resolve(module), runtime.resolve(module), module, pkg, missing);
    }

    static Counts compare(Path root, Path runtime, String module, String pkg, PrintWriter missing) throws IOException {
        String prefix = pkg.replace('.', '/') + "/";
        var reference = new TreeMap<String, Type>();
        var actual = new HashMap<String, Type>();
        try (var files = Files.newDirectoryStream(root.resolve(prefix), "*.class")) {
            for (Path file : files) {
                String name = prefix + file.getFileName().toString().replaceFirst("[.]class$", "");
                if (!inScope(pkg, name.substring(prefix.length()))) continue;
                Type type = read(file, root.getFileSystem() == modules.getFileSystem());
                if (type == null) continue;
                reference.put(name, type);
                var candidate = runtime.resolve(name + ".class");
                if (Files.exists(candidate)) actual.put(name, read(candidate, false));
            }
        }
        Counts counts = new Counts();
        for (var entry : reference.entrySet()) {
            String name = entry.getKey();
            if (!exposed(reference, name)) continue;
            Type target = actual.get(name);
            boolean present = exposed(actual, name) && matches(entry.getValue().flags(), target.flags(), KIND);
            counts.types++;
            if (present) counts.foundTypes++;
            else missing.println(module + "\t" + name + "\tT");
            for (var member : entry.getValue().members().entrySet()) {
                String key = member.getKey();
                Integer flags = present ? target.members().get(key) : null;
                boolean found = flags != null && matches(member.getValue(), flags, STATIC);
                if (key.startsWith("M ")) {
                    counts.methods++;
                    if (found) counts.foundMethods++;
                } else {
                    counts.fields++;
                    if (found) counts.foundFields++;
                }
                if (!found && present) missing.println(module + "\t" + name + "\t" + key);
            }
        }
        return counts;
    }

    static void heading(String label) {
        System.out.printf("| %s | Types | Methods and constructors | Fields |%n", label);
        System.out.println("|---|---:|---:|---:|");
    }

    public static void main(String[] args) throws IOException {
        if (Runtime.version().feature() != 25) throw new IllegalArgumentException("Use OpenJDK 25");
        Path runtime = Path.of(args[0]);
        if (!Files.isDirectory(runtime)) throw new IOException("Missing runtime declarations");
        var finder = ModuleFinder.ofSystem();
        var packages = new TreeMap<String, Map<String, Counts>>();
        Counts total = new Counts();
        System.out.printf("""
            # Java SE 25 declaration inventory

            Generated with OpenJDK %s by `bash tests/compare-java-se.sh`.
            Pass an optional output path to save missing types and members of matched types as TSV.

            Each cell shows matching javawc declarations divided by OpenJDK declarations.
            The reference covers unqualified exports of the modules required by `java.se`.
            The counts and missing-declaration TSV omit preview types and members,
            including nested types of preview classes. Final APIs such as `java.lang.foreign`
            and `ScopedValue` are included for Java 25.
            The entire `java.rmi` module is excluded, including `javax.rmi.ssl`.
            Other exclusions include `java.applet`, `javax.swing`,
            `java.awt.datatransfer`, `java.awt.desktop`, `java.awt.dnd`, `java.awt.event`,
            `java.awt.im` and their subpackages. Within `java.awt`, the inventory selects
            server-side types and their nested types. It also omits `java.awt.image.BufferStrategy`.
            See the [scope rules](../tests/JavaSeDeclarations.java) for the exact type list.
            The inventory omits desktop operations on `Toolkit`, full-screen and display mode
            controls on `GraphicsDevice`, and window translucency and screen buffer capabilities.
            The inventory includes public and protected declarations with
            visible enclosing types and excludes synthetic members and bridge methods.
            Types match by module, binary name, visibility and kind. Members must match
            on the declaring type, JVM name, descriptor, static status and visibility.
            Public declarations can satisfy protected ones.

            This measures the virtual classfiles emitted by the Rust runtime registry.
            It does not test method behavior, inherited substitutions, generic signatures,
            exception declarations, annotations or compatibility with headless execution.

            """, Runtime.version());
        try (var missing = new PrintWriter(args.length > 1 ? Files.newBufferedWriter(Path.of(args[1]))
                                                          : java.io.Writer.nullWriter())) {
            var dependencies = finder.find("java.se").orElseThrow().descriptor().requires();
            for (String module : dependencies.stream().map(dep -> dep.name()).sorted().toList()) {
                if (module.equals("java.rmi")) continue;
                var rows = new TreeMap<String, Counts>();
                var exports = finder.find(module).orElseThrow().descriptor().exports();
                for (String pkg : exports.stream().filter(e -> !e.isQualified())
                        .map(e -> e.source()).sorted().toList()) {
                    if (!inScope(pkg)) continue;
                    Path info = modules.resolve(module).resolve(pkg.replace('.', '/')).resolve("package-info.class");
                    if (Files.exists(info) && preview(parser.parse(info))) continue;
                    Counts declarations = compare(runtime, module, pkg, missing);
                    if (declarations.types != 0) rows.put(pkg, declarations);
                }
                if (!rows.isEmpty()) packages.put(module, rows);
            }
            if (missing.checkError()) throw new IOException("Failed to write missing declarations");
        }
        heading("Module");
        for (var entry : packages.entrySet()) {
            Counts sum = new Counts();
            entry.getValue().values().forEach(sum::add);
            sum.print(entry.getKey());
            total.add(sum);
        }
        total.print("Total");
        for (var entry : packages.entrySet()) {
            System.out.println("\n## " + entry.getKey() + "\n");
            heading("Package");
            entry.getValue().forEach((pkg, counts) -> counts.print(pkg));
        }
    }
}

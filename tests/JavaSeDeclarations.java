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

    record Type(int flags, String owner, Map<String, Integer> members) {}
    static boolean visible(int flags) {
        return (flags & (PUBLIC | PROTECTED)) != 0 && (flags & SYNTHETIC) == 0;
    }

    static Type read(Path path) throws IOException {
        var model = parser.parse(path);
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
        var members = new TreeMap<String, Integer>();
        for (var method : model.methods()) {
            int f = method.flags().flagsMask();
            if (visible(f) && (f & ClassFile.ACC_BRIDGE) == 0)
                members.put("M " + method.methodName().stringValue() + method.methodType().stringValue(), f);
        }
        for (var field : model.fields()) {
            int f = field.flags().flagsMask();
            if (visible(f))
                members.put("F " + field.fieldName().stringValue() + " " + field.fieldType().stringValue(), f);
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
                reference.put(name, read(file));
                var candidate = runtime.resolve(name + ".class");
                if (Files.exists(candidate)) actual.put(name, read(candidate));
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
            The reference covers unqualified exports of the modules required by `java.se`,
            including desktop UI APIs. It includes public and protected declarations with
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
                var rows = new TreeMap<String, Counts>();
                var exports = finder.find(module).orElseThrow().descriptor().exports();
                for (String pkg : exports.stream().filter(e -> !e.isQualified())
                        .map(e -> e.source()).sorted().toList()) {
                    rows.put(pkg, compare(runtime, module, pkg, missing));
                }
                packages.put(module, rows);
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

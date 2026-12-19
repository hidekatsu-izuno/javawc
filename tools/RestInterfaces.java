// Export public declarations only. No method bodies or JARs are linked into javawc.
// tools/low-load java tools/RestInterfaces.java jakarta.ws.rs-api-4.0.0.jar src/runtime_data
import java.io.*;
import java.lang.classfile.*;
import java.lang.classfile.constantpool.*;
import java.nio.file.*;
import java.util.*;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;
import java.util.stream.Collectors;

public class RestInterfaces {
    static String signature(AttributedElement element) {
        return element.findAttribute(Attributes.signature()).map(a -> a.signature().stringValue()).orElse("-");
    }
    static String names(List<ClassEntry> classes) {
        return classes.stream().map(ClassEntry::asInternalName).collect(Collectors.joining(","));
    }
    public static void main(String[] args) throws IOException {
        Path dir = Path.of(args[1]);
        Path constants = dir.resolve("rest-constants.tsv");
        var fields = new TreeSet<String>();
        var owners = new HashSet<String>();
        var api = new ArrayList<String>();
        api.add("# Jakarta REST 4.0 interfaces from tools/RestInterfaces.java. Class, parents, signature, flags or indented method, descriptor, flags, exceptions, signature.");
        try (var jar = new JarFile(args[0])) {
            for (String path : jar.stream().map(JarEntry::getName).filter(n -> n.startsWith("jakarta/ws/rs/") && n.endsWith(".class")).sorted().toList()) {
                ClassModel model;
                try (var stream = jar.getInputStream(jar.getEntry(path))) {
                    model = ClassFile.of().parse(stream.readAllBytes());
                }

                String owner = model.thisClass().asInternalName();
                boolean contract = (model.flags().flagsMask() & 0x2201) == 0x201;
                if (!contract && !Set.of("jakarta/ws/rs/core/Link", "jakarta/ws/rs/core/Response",
                        "jakarta/ws/rs/core/Application", "jakarta/ws/rs/ext/RuntimeDelegate").contains(owner)) continue;
                owners.add(owner);
                api.add(String.join("\t",owner,names(model.interfaces()),signature(model),Integer.toHexString(model.flags().flagsMask() & ~ClassFile.ACC_SUPER)));
                for (var method : model.methods()) {
                    if ((method.flags().flagsMask() & 5) == 0) continue;
                    String exceptions = method.findAttribute(Attributes.exceptions()).map(a -> names(a.exceptions())).orElse("-");
                    api.add(String.join("\t","",method.methodName().stringValue(),method.methodType().stringValue(),
                        Integer.toHexString(method.flags().flagsMask()),exceptions,signature(method)));
                }
                for (var field : model.fields()) {
                    if (field.findAttribute(Attributes.constantValue()).isEmpty()) continue;
                    String value = switch (field.findAttribute(Attributes.constantValue()).get().constant()) {
                        case StringEntry str -> HexFormat.of().formatHex(str.stringValue().getBytes(java.nio.charset.StandardCharsets.UTF_16BE));
                        case LongEntry n -> "%016x".formatted(n.longValue());
                        case IntegerEntry n -> "%08x".formatted(n.intValue());
                        default -> throw new IllegalArgumentException(field.toString());
                    };
                    fields.add(String.join("\t",owner,field.fieldName().stringValue(),field.fieldType().stringValue(),
                        Integer.toHexString(field.flags().flagsMask()),value,"8,11,17,21,25"));
                }
            }
        }
        if (owners.isEmpty()) throw new IOException("No REST interfaces found");
        Files.write(constants,fields);
        Files.write(dir.resolve("rest-interfaces.tsv"),api);
    }
}

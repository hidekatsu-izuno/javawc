import java.lang.classfile.*;
import java.nio.file.*;
import java.util.*;

// Runs on the host JDK. Parse the actual class resources returned by each VM.
class ReadPlatformSignatures {
    public static void main(String[] args) throws Exception {
        for (String line : Files.readAllLines(Path.of(args[0]))) {
            if (!line.startsWith("bytes ")) {
                System.out.println(line);
                continue;
            }
            String[] parts = line.split(" ", 3);
            ClassModel cls = ClassFile.of().parse(Base64.getDecoder().decode(parts[2]));
            System.out.println(cls.thisClass().asInternalName() + " " + cls.majorVersion());
            if (parts[1].equals("null")) {
                List<String> methods = new ArrayList<>();
                for (MethodModel m : cls.methods()) {
                    int flags = m.flags().flagsMask();
                    if ((flags & (ClassFile.ACC_PUBLIC | ClassFile.ACC_PROTECTED)) == 0) continue;
                    var exceptions = m.findAttribute(Attributes.exceptions())
                            .map(e -> e.exceptions().stream().map(c -> c.asInternalName()).toList())
                            .orElse(List.of());
                    methods.add(flags + " " + m.methodName() + m.methodType()
                            + " " + signature(m) + " " + exceptions);
                }
                Collections.sort(methods);
                methods.forEach(System.out::println);
            } else {
                FieldModel f = cls.fields().stream().filter(field -> field.fieldName().equalsString(parts[1]))
                        .findFirst().orElseThrow();
                System.out.println(f.flags().flagsMask() + " " + f.fieldName() + " " + f.fieldType() + " " + signature(f));
            }
        }
    }

    static String signature(AttributedElement element) {
        return element.findAttribute(Attributes.signature()).map(a -> a.signature().stringValue()).orElse("-");
    }
}

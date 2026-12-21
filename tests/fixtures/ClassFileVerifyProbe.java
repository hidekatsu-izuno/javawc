import java.io.IOException;
import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;
import java.lang.classfile.ClassFile;
import java.lang.classfile.ClassModel;
import java.nio.file.Path;
import java.util.List;

public class ClassFileVerifyProbe {
    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.TYPE_USE, ElementType.METHOD, ElementType.PARAMETER})
    @interface Tag {
        int[] values() default {1, 2};
        Class<?> type() default String.class;
        Retention nested() default @Retention(RetentionPolicy.RUNTIME);
    }

    static class Sample {
        static int first() { return 73; }
        static int second() { return 91; }
        @Tag(values = {3, 5}, nested = @Retention(RetentionPolicy.CLASS))
        static Number branch(@Tag int x) {
            try {
                if (x == 0) return null;
                return Integer.valueOf(12 / x);
            } catch (ArithmeticException ex) {
                return -1;
            }
        }
    }

    static void patch(byte[] bytes, int value, int opcode) {
        // javac emits bipush <value>, ireturn. Preserve the instruction lengths.
        for (int i = 0; i + 2 < bytes.length; i++) {
            if (bytes[i] == 16 && bytes[i + 1] == value && bytes[i + 2] == (byte) 172) {
                bytes[i + 2] = (byte) opcode;
                return;
            }
        }
        throw new AssertionError("missing bipush");
    }

    static void show(List<VerifyError> errors) {
        int duplicates = 0, sizes = 0, constants = 0, locals = 0;
        for (VerifyError error : errors) {
            if (error.getMessage() == null || error.getMessage().isEmpty())
                throw new AssertionError("missing diagnostic");
            String message = error.getMessage();
            if (message.startsWith("Multiple ") && message.contains(" attributes in ")) duplicates++;
            if (message.startsWith("Wrong ") && message.contains(" attribute length in ")) sizes++;
            if (message.startsWith("Bad constant value type in ")) constants++;
            if (message.startsWith("Arguments can't fit into locals in ")) locals++;
        }
        System.out.println(errors.size() + " duplicates=" + duplicates + " sizes=" + sizes
                + " constants=" + constants + " locals=" + locals);
    }

    public static void main(String[] args) throws IOException {
        ClassFile cf = ClassFile.of();
        byte[] bytes = ClassFileVerifyProbe.class.getResourceAsStream("/sample.bin").readAllBytes();
        show(cf.verify(Path.of(args[0])));
        show(cf.verify(bytes));
        show(cf.verify(cf.parse(bytes)));
        show(cf.verify(ClassFileVerifyProbe.class.getResourceAsStream("/tag.bin").readAllBytes()));
        show(cf.verify(ClassFileVerifyProbe.class.getResourceAsStream("/wrong.bin").readAllBytes()));
        for (int i = 1; i < args.length; i++) {
            System.out.println(args[i]);
            byte[] input = ClassFileVerifyProbe.class.getResourceAsStream("/" + args[i] + ".bin").readAllBytes();
            show(cf.verify(input));
            ClassModel parsed = cf.parse(input);
            show(cf.verify(parsed));
            if (args[i].equals("Triple") || args[i].equals("Synthetic")
                    || args[i].equals("Deprecated") || args[i].equals("VendorData")) {
                System.out.println(parsed.attributes().size());
                System.out.println(parsed.attributes().get(0).attributeMapper().allowMultiple());
            }
        }
        patch(bytes, 73, 176); // areturn with an int
        show(cf.verify(bytes));
        patch(bytes, 91, 173); // lreturn with an int
        ClassModel model = cf.parse(bytes);
        show(cf.verify(model));
        show(cf.verify(model));
        show(cf.verify(bytes));
        bytes[0] = 0;
        show(cf.verify(bytes));
        try {
            cf.verify(Path.of(args[0] + ".absent"));
        } catch (IOException expected) {
            System.out.println("io");
        }
        try {
            cf.verify((byte[]) null);
        } catch (NullPointerException expected) {
            System.out.println("null bytes");
        }
        try {
            cf.verify((ClassModel) null);
        } catch (NullPointerException expected) {
            System.out.println("null model");
        }
    }
}
